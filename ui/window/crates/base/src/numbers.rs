// SPDX-License-Identifier: AGPL-3.0-or-later

//! Numbers in texts.

/// As `Intl.NumberFormat('en')` writes it: groups of three, at most three decimals.
pub fn number(value: f64) -> String {
    fixed(value, 0, 3)
}

/// The same with from `least` to `most` decimals.
pub fn fixed(value: f64, least: usize, most: usize) -> String {
    if !value.is_finite() {
        return if value.is_nan() { "NaN" } else if value > 0.0 { "∞" } else { "-∞" }.into();
    }
    // `Intl` rounds the digits that are shown for the value (1.0005), not what the computer holds (1.00049...).
    let digits = value.abs().to_string();
    let (whole, part) = digits.split_once('.').unwrap_or((&digits, ""));
    let mut kept: Vec<u8> = whole.bytes().chain(part.bytes().take(most)).collect();
    if part.as_bytes().get(most).is_some_and(|digit| *digit >= b'5') {
        let nines = kept.iter().rev().take_while(|digit| **digit == b'9').count();
        let at = kept.len() - nines;
        kept[at..].fill(b'0');
        match at.checked_sub(1) {
            Some(at) => kept[at] += 1,
            None => kept.insert(0, b'1'),
        }
    }
    let mut part = kept.split_off(kept.len() - most.min(part.len()));
    let mut out = String::with_capacity(kept.len() * 2);
    if value.is_sign_negative() {
        out.push('-');
    }
    for (i, digit) in kept.iter().enumerate() {
        if i > 0 && (kept.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*digit as char);
    }
    let shown = part.iter().rposition(|digit| *digit != b'0').map_or(0, |last| last + 1).max(least);
    part.resize(part.len().max(shown), b'0');
    if shown > 0 {
        out.push('.');
        out.extend(part[..shown].iter().map(|digit| *digit as char));
    }
    out
}

/// `String(value)`
pub fn plain(value: f64) -> String {
    if value == 0.0 {
        "0".into()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_intl() {
        let shown = [0.0, 7.0, 999.0, 1000.0, 1234567.0, -1234.5, 0.0625, 1.0005, 0.9996, 999.9999, 12.3456].map(number);
        assert_eq!(shown, ["0", "7", "999", "1,000", "1,234,567", "-1,234.5", "0.063", "1.001", "1", "1,000", "12.346"]);
        assert_eq!([fixed(1.5, 2, 2), fixed(2.345, 0, 1), fixed(2.5, 0, 0), fixed(3.0, 1, 1)], ["1.50", "2.3", "3", "3.0"]);
        assert_eq!([plain(1234.0), plain(0.5), plain(-0.0)], ["1234", "0.5", "0"]);
    }
}
