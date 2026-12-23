// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/list/CompareStrings.ts

use std::cmp::Ordering;

/// By UTF-16 units, as `<` does in the source; for characters past U+FFFF that is another order than Rust's.
pub fn compare_strings(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units() {
        assert_eq!(compare_strings("a", "b"), Ordering::Less);
        assert_eq!(compare_strings("b", "B"), Ordering::Greater);
        assert_eq!(compare_strings("😀", "\u{ffff}"), Ordering::Less);
    }
}
