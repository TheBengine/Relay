// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/utils/ThumbHashUtils.ts and the npm package thumbhash

use super::lru::Lru;
use std::cell::RefCell;
use std::f64::consts::PI;
use view::Str;

thread_local! {
    static DECODED: RefCell<Lru<Option<Str>>> = RefCell::new(Lru::new(1024, u64::MAX));
}

/// The blurred stand-in of a picture as a `data:` address.
pub fn decode_thumb_hash_data_url(placeholder: &str) -> Option<Str> {
    if placeholder.is_empty() {
        return None;
    }
    if let Some(known) = DECODED.with_borrow_mut(|all| all.get(placeholder)) {
        return known;
    }
    let bytes = view::dom::window().atob(placeholder).ok();
    let url = bytes.and_then(|text| {
        let hash: Vec<u8> = text.chars().map(|c| c as u8).collect();
        let (width, height, rgba) = to_rgba(&hash)?;
        let binary: String = png(width, height, &rgba).into_iter().map(char::from).collect();
        let base64 = view::dom::window().btoa(&binary).ok()?;
        Some(Str::from(format!("data:image/png;base64,{base64}")))
    });
    DECODED.with_borrow_mut(|all| all.insert(placeholder.to_owned().into(), url.clone(), 1));
    url
}

fn to_rgba(hash: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let at = |i: usize| hash.get(i).copied().unwrap_or(0) as u32;
    if hash.len() < 5 {
        return None;
    }
    let header24 = at(0) | at(1) << 8 | at(2) << 16;
    let header16 = at(3) | at(4) << 8;
    let l_dc = (header24 & 63) as f64 / 63.0;
    let p_dc = (header24 >> 6 & 63) as f64 / 31.5 - 1.0;
    let q_dc = (header24 >> 12 & 63) as f64 / 31.5 - 1.0;
    let l_scale = (header24 >> 18 & 31) as f64 / 31.0;
    let has_alpha = header24 >> 23 != 0;
    let p_scale = (header16 >> 3 & 63) as f64 / 63.0;
    let q_scale = (header16 >> 9 & 63) as f64 / 63.0;
    let is_landscape = header16 >> 15 != 0;
    let long = if has_alpha { 5 } else { 7 };
    let short = (header16 & 7) as usize;
    let (lx, ly) = if is_landscape { (long, short) } else { (short, long) };
    let ratio = lx as f64 / ly as f64;
    let (lx, ly) = (lx.max(3), ly.max(3));
    let a_dc = if has_alpha { (at(5) & 15) as f64 / 15.0 } else { 1.0 };
    let a_scale = (at(5) >> 4) as f64 / 15.0;

    let start = if has_alpha { 6 } else { 5 };
    let mut index = 0;
    let mut channel = |nx: usize, ny: usize, scale: f64| {
        let mut factors = Vec::new();
        for cy in 0..ny {
            for cx in usize::from(cy == 0)..nx {
                if cx * ny >= nx * (ny - cy) {
                    break;
                }
                let nibble = at(start + (index >> 1)) >> ((index & 1) << 2) & 15;
                index += 1;
                factors.push((nibble as f64 / 7.5 - 1.0) * scale);
            }
        }
        factors
    };
    let l_ac = channel(lx, ly, l_scale);
    let p_ac = channel(3, 3, p_scale * 1.25);
    let q_ac = channel(3, 3, q_scale * 1.25);
    let a_ac = if has_alpha { channel(5, 5, a_scale) } else { Vec::new() };

    let round = |value: f64| (value + 0.5).floor() as usize;
    let width = round(if ratio > 1.0 { 32.0 } else { 32.0 * ratio });
    let height = round(if ratio > 1.0 { 32.0 / ratio } else { 32.0 });
    if width == 0 || height == 0 || width > 100 || height > 100 {
        return None;
    }
    let waves = |at: usize, size: usize, count: usize| -> Vec<f64> {
        (0..count).map(|c| js_sys::Math::cos(PI / size as f64 * (at as f64 + 0.5) * c as f64)).collect()
    };
    let least = if has_alpha { 5 } else { 3 };
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let (fx, fy) = (waves(x, width, lx.max(least)), waves(y, height, ly.max(least)));
            // `together`: which product comes first, as in the source, so that both round alike.
            let sum = |from: f64, factors: &[f64], nx: usize, ny: usize, together: bool| {
                let (mut sum, mut j) = (from, 0);
                for cy in 0..ny {
                    let fy2 = fy[cy] * 2.0;
                    for cx in usize::from(cy == 0)..nx {
                        if cx * ny >= nx * (ny - cy) {
                            break;
                        }
                        sum += if together { factors[j] * (fx[cx] * fy2) } else { factors[j] * fx[cx] * fy2 };
                        j += 1;
                    }
                }
                sum
            };
            let l = sum(l_dc, &l_ac, lx, ly, false);
            let p = sum(p_dc, &p_ac, 3, 3, true);
            let q = sum(q_dc, &q_ac, 3, 3, true);
            let a = if has_alpha { sum(a_dc, &a_ac, 5, 5, false) } else { a_dc };
            let b = l - 2.0 / 3.0 * p;
            let r = (3.0 * l - b + q) / 2.0;
            let g = r - q;
            rgba.extend([r, g, b, a].map(|part| (255.0 * part.min(1.0)).max(0.0) as u8));
        }
    }
    Some((width, height, rgba))
}

/// A PNG with everything uncompressed.
fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    const TABLE: [u32; 16] = [
        0, 498536548, 997073096, 651767980, 1994146192, 1802195444, 1303535960, 1342533948, 3988292384, 4027552580,
        3604390888, 3412177804, 2607071920, 2262029012, 2685067896, 3183342108,
    ];
    let row = width * 4 + 1;
    let data = 6 + height * (5 + row);
    let mut bytes = vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, (width >> 8) as u8, width as u8, 0, 0,
        (height >> 8) as u8, height as u8, 8, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    bytes.extend((data as u32).to_be_bytes());
    bytes.extend([73, 68, 65, 84, 120, 1]);
    let (mut a, mut b) = (1u32, 0u32);
    for (y, line) in rgba.chunks(row - 1).enumerate() {
        let low = row as u16;
        bytes.push(u8::from(y + 1 == height));
        bytes.extend(low.to_le_bytes());
        bytes.extend((!low).to_le_bytes());
        bytes.push(0);
        b = (b + a) % 65521;
        for byte in line {
            bytes.push(*byte);
            a = (a + *byte as u32) % 65521;
            b = (b + a) % 65521;
        }
    }
    bytes.extend((b as u16).to_be_bytes());
    bytes.extend((a as u16).to_be_bytes());
    bytes.extend([0, 0, 0, 0, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130]);
    for (start, end) in [(12, 29), (37, 41 + data)] {
        let mut c = !0u32;
        for byte in &bytes[start..end] {
            c ^= *byte as u32;
            c = c >> 4 ^ TABLE[(c & 15) as usize];
            c = c >> 4 ^ TABLE[(c & 15) as usize];
        }
        bytes[end..end + 4].copy_from_slice(&(!c).to_be_bytes());
    }
    bytes
}
