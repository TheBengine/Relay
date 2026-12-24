// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/webhook/utils/WebhookUtils.ts

//! The words are those of the package `unique-names-generator` 4 (MIT), which the source uses.

use base::Str;

fn one_of(words: &str, random: f64) -> String {
    let words: Vec<&str> = words.split_whitespace().collect();
    let word = words[((random * words.len() as f64) as usize).min(words.len() - 1)];
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// "Brave Otter"
pub fn generate_webhook_name() -> Str {
    let adjective = one_of(include_str!("adjectives.txt"), js_sys::Math::random());
    let animal = one_of(include_str!("animals.txt"), js_sys::Math::random());
    format!("{adjective} {animal}").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begins_with_a_capital() {
        assert_eq!(one_of("able zebra", 0.0), "Able");
        assert_eq!(one_of("able zebra", 1.0), "Zebra");
    }
}
