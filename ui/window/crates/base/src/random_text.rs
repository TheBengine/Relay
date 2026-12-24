// SPDX-License-Identifier: AGPL-3.0-or-later

//! Texts made of the pieces that a reader of texts trips over, for tests: no text that somebody
//! writes may stop the window. The same seed makes the same texts.

pub struct RandomText(u64);

impl RandomText {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % most.max(1)
    }

    /// Up to `most` of `pieces` after each other, now and then a letter of more than one byte or a cut piece.
    pub fn text(&mut self, pieces: &[&str], most: usize) -> String {
        const LETTERS: &[&str] = &["a", "Z", "0", "9", " ", "\n", "\t", "\r\n", "æ", "ß", "İ", "中", "🎉", "👨‍👩‍👧", "🇩🇰", "🇩", "\u{200D}", "\u{FE0F}", "e\u{301}", "\u{202E}", "\0", "\u{FEFF}", "\u{A0}"];
        let mut out = String::new();
        for _ in 0..=self.below(most) {
            match self.below(8) {
                0 | 1 => out += LETTERS[self.below(LETTERS.len())],
                2 => {
                    let piece = pieces[self.below(pieces.len())];
                    let count = piece.chars().count();
                    out.extend(piece.chars().take(self.below(count + 1)));
                }
                _ => out += pieces[self.below(pieces.len())],
            }
        }
        out
    }
}

/// Runs `check` on `times` texts and says which text it was that made it stop or take long.
pub fn survives(times: u64, pieces: &[&str], most: usize, check: impl Fn(&str, &mut RandomText)) {
    let times = std::env::var("RANDOM_TEXTS").ok().and_then(|times| times.parse().ok()).unwrap_or(times);
    let mut found = Vec::new();
    for seed in 1..=times {
        let mut random = RandomText::new(seed);
        let text = random.text(pieces, most);
        let start = std::time::Instant::now();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&text, &mut random)));
        let took = start.elapsed().as_millis();
        if result.is_err() || took > 2000 {
            found.push(format!("seed {seed}, {took} ms, {}: {text:?}", if result.is_err() { "stopped" } else { "slow" }));
        }
    }
    found.sort_by_key(String::len);
    assert!(found.is_empty(), "{} of {times} texts:\n{}", found.len(), found[..found.len().min(5)].join("\n"));
}
