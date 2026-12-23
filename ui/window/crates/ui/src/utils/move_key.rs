// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/list/MoveKey.ts

use view::Str;

/// The keys with one of them at another place; an index past the ends means the end.
pub fn move_key(keys: &[Str], key: &str, target_index: isize) -> Vec<Str> {
    let mut next: Vec<Str> = keys.iter().filter(|known| **known != *key).cloned().collect();
    let Some(moved) = keys.iter().find(|known| **known == *key) else { return next };
    let to = usize::try_from(target_index).unwrap_or(0).min(keys.len() - 1).min(next.len());
    next.insert(to, moved.clone());
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves() {
        let keys: Vec<Str> = ["a", "b", "c"].map(Str::from).to_vec();
        let moved = |key, to| move_key(&keys, key, to).join("");
        assert_eq!([moved("a", 1), moved("a", 9), moved("c", -3), moved("x", 0)], ["bac", "bca", "cab", "abc"]);
    }
}
