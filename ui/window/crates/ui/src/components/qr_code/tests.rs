// SPDX-License-Identifier: AGPL-3.0-or-later

use super::encode::QrCode;

/// Width, a sum over all squares and the text, as qrcode 1.5.4 makes them.
const MADE: &str = include_str!("made_by_qrcode.txt");

#[test]
fn same_squares_as_the_library() {
    let mut wrong = Vec::new();
    for line in MADE.lines() {
        let mut parts = line.splitn(3, '\t');
        let (size, sum, text) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
        let code = QrCode::new(text).unwrap();
        let own = code.dark.iter().fold(2_166_136_261u32, |sum, dark| (sum ^ u32::from(*dark)).wrapping_mul(16_777_619));
        if (code.size.to_string().as_str(), own.to_string().as_str()) != (size, sum) {
            wrong.push(format!("{} for {size}: {text}", code.size));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn nothing_for_nothing_or_too_much() {
    assert!(QrCode::new("").is_none());
    assert!(QrCode::new(&"x".repeat(2332)).is_none());
}
