// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/lib/placeholder-gradient/index.ts

const HUES: [i32; 9] = [220, 260, 300, 340, 20, 60, 110, 150, 190];

fn hash(text: &str) -> i32 {
    let hash = text.encode_utf16().fold(2_166_136_261_u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(16_777_619));
    // The source shifts it as a signed number.
    hash as i32
}

/// A negative place is outside the list: the source then writes `undefined`, and the browser drops the whole rule.
fn hue(seed: i32, offset: i64) -> String {
    let place = usize::try_from((i64::from(seed) + offset) % 9).ok();
    place.and_then(|place| HUES.get(place)).map_or_else(|| "undefined".to_owned(), i32::to_string)
}

/// The `background` of something without a picture, always the same for the same seed.
pub fn deterministic_placeholder_gradient(seed: &str) -> String {
    let hash = hash(if seed.is_empty() { "device" } else { seed });
    let part = |least: i32, shift: u32, mask: i32| least + ((hash >> shift) & mask);
    let (h1, h2, h3) = (hue(hash, 0), hue(hash >> 3, 4), hue(hash >> 6, 7));
    let (s1, s2) = (part(40, 9, 0x1f), part(36, 12, 0x1f));
    let (l1, l2, l3) = (part(22, 15, 0x0f), part(18, 18, 0x0f), part(12, 21, 0x0b));
    let (x1, y1) = (part(18, 10, 0x3f), part(22, 14, 0x3f));
    let (x2, y2) = (part(60, 18, 0x1f), part(48, 22, 0x1f));
    let last = (l3 - 4).max(8);
    format!(
        "radial-gradient(circle at {x1}% {y1}%, hsl({h1} {s1}% {l1}%) 0%, transparent 58%),\
         radial-gradient(circle at {x2}% {y2}%, hsl({h2} {s2}% {l2}%) 0%, transparent 62%),\
         linear-gradient(140deg, hsl({h3} 30% {l3}%), hsl({h1} 26% {last}%))"
    )
}
