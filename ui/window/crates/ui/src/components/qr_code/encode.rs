// SPDX-License-Identifier: AGPL-3.0-or-later
// After qrcode 1.5.4 (MIT, Copyright (c) 2012 Ryan Day), lib/core, which the source draws its codes with

//! Text to a QR code, square for square as that library makes it: medium error correction, the smallest version that
//! holds the text, the way it splits a text into digits, capitals and bytes, and the way it chooses a mask.

/// All codewords of a version, those for correction at level M, and the blocks they come in.
const CODEWORDS: [usize; 40] = [
    26, 44, 70, 100, 134, 172, 196, 242, 292, 346, 404, 466, 532, 581, 655, 733, 815, 901, 991, 1085, 1156,
    1258, 1364, 1474, 1588, 1706, 1828, 1921, 2051, 2185, 2323, 2465, 2611, 2761, 2876, 3034, 3196, 3362,
    3532, 3706,
];
const CORRECTION: [usize; 40] = [
    10, 16, 26, 36, 48, 64, 72, 88, 110, 130, 150, 176, 198, 216, 240, 280, 308, 338, 364, 416, 442, 476, 504,
    560, 588, 644, 700, 728, 784, 812, 868, 924, 980, 1036, 1064, 1120, 1204, 1260, 1316, 1372,
];
const BLOCKS: [usize; 40] = [
    1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29,
    31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
];
const CAPITALS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// How a stretch of the text is written. The number is the one that stands before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Digits = 1,
    Capitals = 2,
    Bytes = 4,
}

impl Mode {
    fn of(letter: char) -> Self {
        match letter {
            '0'..='9' => Self::Digits,
            _ if CAPITALS.contains(letter) => Self::Capitals,
            _ => Self::Bytes,
        }
    }

    fn bits(self, length: usize) -> usize {
        match self {
            Self::Digits => 10 * (length / 3) + if length % 3 > 0 { length % 3 * 3 + 1 } else { 0 },
            Self::Capitals => 11 * (length / 2) + 6 * (length % 2),
            Self::Bytes => 8 * length,
        }
    }

    /// The bits that say how long the stretch is.
    fn count_bits(self, version: usize) -> usize {
        let of = match self {
            Self::Digits => [10, 12, 14],
            Self::Capitals => [9, 11, 13],
            Self::Bytes => [8, 16, 16],
        };
        of[usize::from(version >= 10) + usize::from(version >= 27)]
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Stretch {
    mode: Mode,
    /// Digits and capitals are one byte each, so its length counts for every mode.
    text: String,
}

fn split(text: &str) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = Vec::new();
    for letter in text.chars() {
        let mode = Mode::of(letter);
        match all.last_mut() {
            Some(last) if last.mode == mode => last.text.push(letter),
            _ => all.push(Stretch { mode, text: letter.into() }),
        }
    }
    all
}

/// Changing the mode costs bits, so a short stretch may do better in the mode beside it. The library looks for the
/// cheapest way with estimates that are sometimes off; the same ones are made here.
fn cheapest(stretches: Vec<Stretch>, version: usize) -> Vec<Stretch> {
    struct Choice {
        group: usize,
        mode: Mode,
        /// Letters of this mode counted so far.
        run: usize,
        cost: Option<usize>,
        before: Option<usize>,
        next: Vec<(usize, usize)>,
    }
    let mut choices: Vec<Choice> = Vec::new();
    let mut previous = 0..0;
    for (group, stretch) in stretches.iter().enumerate() {
        let length = stretch.text.len();
        let modes: &[Mode] = match stretch.mode {
            Mode::Digits => &[Mode::Digits, Mode::Capitals, Mode::Bytes],
            Mode::Capitals => &[Mode::Capitals, Mode::Bytes],
            Mode::Bytes => &[Mode::Bytes],
        };
        let first = choices.len();
        for &mode in modes {
            let own = mode.bits(length) + 4 + mode.count_bits(version);
            let this = choices.len();
            let cost = (group == 0).then_some(own);
            choices.push(Choice { group, mode, run: 0, cost, before: None, next: Vec::new() });
            for from in &mut choices[previous.clone()] {
                if from.mode == mode {
                    from.next.push((this, mode.bits(from.run + length) - mode.bits(from.run)));
                    from.run += length;
                } else {
                    from.run = length;
                    from.next.push((this, own));
                }
            }
        }
        previous = first..choices.len();
    }
    // Dijkstra with a queue that keeps the order of equals, which decides between ways of the same length.
    let mut queue: Vec<(usize, usize)> = (0..choices.len()).filter_map(|at| Some((choices[at].cost?, at))).collect();
    queue.sort_by_key(|(cost, _)| *cost);
    let mut end: Option<(usize, usize)> = None;
    while !queue.is_empty() {
        let (cost, at) = queue.remove(0);
        if previous.contains(&at) && end.is_none_or(|(known, _)| known > cost) {
            end = Some((cost, at));
        }
        for (to, more) in std::mem::take(&mut choices[at].next) {
            if choices[to].cost.is_none_or(|known| known > cost + more) {
                choices[to].cost = Some(cost + more);
                choices[to].before = Some(at);
                queue.push((cost + more, to));
                queue.sort_by_key(|(cost, _)| *cost);
            }
        }
    }
    let way: Vec<usize> = std::iter::successors(end.map(|(_, at)| at), |at| choices[*at].before).collect();
    let mut joined: Vec<Stretch> = Vec::new();
    for at in way.into_iter().rev() {
        let Choice { group, mode, .. } = choices[at];
        match joined.last_mut() {
            Some(last) if last.mode == mode => last.text.push_str(&stretches[group].text),
            _ => joined.push(Stretch { mode, text: stretches[group].text.clone() }),
        }
    }
    joined
}

fn data_bits(version: usize) -> usize {
    (CODEWORDS[version - 1] - CORRECTION[version - 1]) * 8
}

fn smallest_version(stretches: &[Stretch]) -> Option<usize> {
    (1..=40).find(|version| {
        let size = |part: &Stretch| 4 + part.mode.count_bits(*version) + part.mode.bits(part.text.len());
        stretches.iter().map(size).sum::<usize>() <= data_bits(*version)
    })
}

#[derive(Default)]
struct Bits(Vec<bool>);
impl Bits {
    fn put(&mut self, value: usize, length: usize) {
        self.0.extend((0..length).rev().map(|bit| value >> bit & 1 == 1));
    }
}

fn write(stretches: &[Stretch], version: usize) -> Vec<u8> {
    let mut bits = Bits::default();
    for Stretch { mode, text } in stretches {
        bits.put(*mode as usize, 4);
        bits.put(text.len(), mode.count_bits(version));
        let capital = |letter: u8| CAPITALS.bytes().position(|one| one == letter).unwrap_or_default();
        match mode {
            Mode::Digits => {
                for three in text.as_bytes().chunks(3) {
                    let number = three.iter().fold(0, |all, digit| all * 10 + usize::from(digit - b'0'));
                    bits.put(number, three.len() * 3 + 1);
                }
            }
            Mode::Capitals => {
                for two in text.as_bytes().chunks(2) {
                    let number = two.iter().fold(0, |all, letter| all * 45 + capital(*letter));
                    bits.put(number, if two.len() == 2 { 11 } else { 6 });
                }
            }
            Mode::Bytes => text.bytes().for_each(|byte| bits.put(byte.into(), 8)),
        }
    }
    let room = data_bits(version);
    if bits.0.len() + 4 <= room {
        bits.put(0, 4);
    }
    bits.0.resize(bits.0.len().next_multiple_of(8), false);
    let mut bytes: Vec<u8> = bits.0.chunks(8).map(|byte| byte.iter().fold(0, |all, bit| all << 1 | u8::from(*bit))).collect();
    let filler = [0xEC, 0x11].into_iter().cycle().take(room / 8 - bytes.len());
    bytes.extend(filler);
    bytes
}

/// Multiplies in the field of 256 elements that the code counts in.
fn times(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0;
    while b > 0 {
        if b & 1 == 1 {
            product ^= a;
        }
        a = a << 1 ^ if a & 0x80 > 0 { 0x1D } else { 0 };
        b >>= 1;
    }
    product
}

/// Reed and Solomon's correction of a block, `count` bytes long.
fn correction(block: &[u8], count: usize) -> Vec<u8> {
    let mut divisor = vec![1];
    let mut power = 1;
    for _ in 0..count {
        divisor.push(0);
        for at in (1..divisor.len()).rev() {
            divisor[at] ^= times(divisor[at - 1], power);
        }
        power = times(power, 2);
    }
    let mut rest = vec![0; count];
    for byte in block {
        let factor = byte ^ rest[0];
        rest.rotate_left(1);
        rest[count - 1] = 0;
        rest.iter_mut().zip(&divisor[1..]).for_each(|(rest, by)| *rest ^= times(*by, factor));
    }
    rest
}

/// The blocks of data and then those of correction, a byte of each in turn.
fn interleave(data: &[u8], version: usize) -> Vec<u8> {
    let (all, blocks) = (CODEWORDS[version - 1], BLOCKS[version - 1]);
    let short = data.len() / blocks;
    let short_blocks = blocks - all % blocks;
    let count = all / blocks - short;
    let (shorter, longer) = data.split_at(short_blocks * short);
    let parts: Vec<&[u8]> = shorter.chunks(short).chain(longer.chunks(short + 1)).collect();
    let corrections: Vec<Vec<u8>> = parts.iter().map(|part| correction(part, count)).collect();
    let data = (0..=short).flat_map(|at| parts.iter().filter_map(move |part| part.get(at).copied()));
    let more = (0..count).flat_map(|at| corrections.iter().map(move |part| part[at]));
    data.chain(more).collect()
}

/// `size` squares wide; `dark` row by row.
pub struct QrCode {
    pub size: usize,
    pub dark: Vec<bool>,
    fixed: Vec<bool>,
}

impl QrCode {
    /// `None` when the text is empty or too long.
    pub fn new(text: &str) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let raw = split(text);
        let estimate = smallest_version(&raw).unwrap_or(40);
        let stretches = cheapest(raw, estimate);
        let version = smallest_version(&stretches)?;
        let size = version * 4 + 17;
        let mut code = Self { size, dark: vec![false; size * size], fixed: vec![false; size * size] };
        code.draw_patterns(version);
        code.draw_format(0);
        code.draw_data(&interleave(&write(&stretches, version), version));
        let mut best = (0, usize::MAX);
        for mask in 0..8 {
            code.draw_format(mask);
            code.apply(mask);
            let penalty = code.penalty();
            code.apply(mask);
            if penalty < best.1 {
                best = (mask, penalty);
            }
        }
        code.apply(best.0);
        code.draw_format(best.0);
        Some(code)
    }

    pub fn is_dark(&self, row: usize, column: usize) -> bool {
        self.dark[row * self.size + column]
    }

    fn fix(&mut self, row: usize, column: usize, dark: bool) {
        let at = row * self.size + column;
        self.dark[at] = dark;
        self.fixed[at] = true;
    }

    fn draw_patterns(&mut self, version: usize) {
        let size = self.size;
        for (top, left) in [(0, 0), (size - 7, 0), (0, size - 7)] {
            for row in top.saturating_sub(1)..(top + 8).min(size) {
                for column in left.saturating_sub(1)..(left + 8).min(size) {
                    let away = (row as isize - top as isize - 3).abs().max((column as isize - left as isize - 3).abs());
                    self.fix(row, column, away != 2 && away != 4);
                }
            }
        }
        for at in 8..size - 8 {
            self.fix(at, 6, at % 2 == 0);
            self.fix(6, at, at % 2 == 0);
        }
        let places = alignment(version, size);
        for (i, &row) in places.iter().enumerate() {
            for (j, &column) in places.iter().enumerate() {
                let last = places.len() - 1;
                if matches!((i, j), (0, 0)) || (i, j) == (0, last) || (i, j) == (last, 0) {
                    continue;
                }
                for r in 0..5 {
                    for c in 0..5 {
                        self.fix(row + r - 2, column + c - 2, r.abs_diff(2).max(c.abs_diff(2)) != 1);
                    }
                }
            }
        }
        if version >= 7 {
            let bits = with_remainder(version, 12, 0x1F25);
            for i in 0..18 {
                let (near, far) = (i / 3, i % 3 + size - 11);
                self.fix(near, far, bits >> i & 1 == 1);
                self.fix(far, near, bits >> i & 1 == 1);
            }
        }
    }

    /// Which mask is used, twice. Level M has the number 0.
    fn draw_format(&mut self, mask: usize) {
        let size = self.size;
        let bits = with_remainder(mask, 10, 0x537) ^ 0x5412;
        for i in 0..15 {
            let dark = bits >> i & 1 == 1;
            let row = match i {
                0..=5 => i,
                6 | 7 => i + 1,
                _ => size - 15 + i,
            };
            let column = match i {
                0..=7 => size - i - 1,
                8 => 7,
                _ => 14 - i,
            };
            self.fix(row, 8, dark);
            self.fix(8, column, dark);
        }
        self.fix(size - 8, 8, true);
    }

    /// Two columns at a time from the right, up and down in turn, past the upright line of the timing pattern.
    fn draw_data(&mut self, data: &[u8]) {
        let size = self.size;
        let mut bits = data.iter().flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1 == 1));
        let columns = (7..size).rev().step_by(2).chain([5, 3, 1]);
        for (turn, right) in columns.enumerate() {
            for step in 0..size {
                let row = if turn % 2 == 0 { size - 1 - step } else { step };
                for column in [right, right - 1] {
                    let at = row * size + column;
                    if !self.fixed[at] {
                        self.dark[at] = bits.next().unwrap_or(false);
                    }
                }
            }
        }
    }

    fn apply(&mut self, mask: usize) {
        for at in 0..self.dark.len() {
            let (i, j) = (at / self.size, at % self.size);
            let turned = match mask {
                0 => (i + j) % 2 == 0,
                1 => i % 2 == 0,
                2 => j % 3 == 0,
                3 => (i + j) % 3 == 0,
                4 => (i / 2 + j / 3) % 2 == 0,
                5 => i * j % 2 + i * j % 3 == 0,
                6 => (i * j % 2 + i * j % 3) % 2 == 0,
                _ => (i * j % 3 + (i + j) % 2) % 2 == 0,
            };
            self.dark[at] ^= turned && !self.fixed[at];
        }
    }

    /// How hard the code is to read: long lines, blocks of four, what looks like a corner, too dark or too light.
    fn penalty(&self) -> usize {
        let size = self.size;
        let mut points = 0;
        for line in 0..size {
            for upright in [false, true] {
                let squares = (0..size).map(|at| if upright { self.is_dark(at, line) } else { self.is_dark(line, at) });
                let (mut run, mut last, mut seen) = (0, None, 0u32);
                let of_run = |run: usize| if run >= 5 { run - 2 } else { 0 };
                for (at, dark) in squares.enumerate() {
                    if last != Some(dark) {
                        points += of_run(run);
                        (run, last) = (0, Some(dark));
                    }
                    run += 1;
                    seen = seen << 1 & 0x7FF | u32::from(dark);
                    if at >= 10 && matches!(seen, 0x5D0 | 0x05D) {
                        points += 40;
                    }
                }
                points += of_run(run);
            }
        }
        for row in 0..size - 1 {
            for column in 0..size - 1 {
                let four = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(r, c)| self.is_dark(row + r, column + c));
                if four == [true; 4] || four == [false; 4] {
                    points += 3;
                }
            }
        }
        let share = self.dark.iter().filter(|dark| **dark).count() * 100;
        points + share.div_ceil(self.dark.len() * 5).abs_diff(10) * 10
    }
}

/// The rows and columns of the small squares.
fn alignment(version: usize, size: usize) -> Vec<usize> {
    if version == 1 {
        return Vec::new();
    }
    let count = version / 7 + 2;
    let apart = if size == 145 { 26 } else { (size - 13).div_ceil(2 * count - 2) * 2 };
    let mut places: Vec<usize> = (0..count - 1).map(|i| size - 7 - i * apart).collect();
    places.push(6);
    places.reverse();
    places
}

/// `value` and behind it, `length` bits long, what is left when it is divided by `by`.
fn with_remainder(value: usize, length: u32, by: usize) -> usize {
    let mut rest = value << length;
    while rest >> length > 0 {
        rest ^= by << (rest.ilog2() - length);
    }
    value << length | rest
}
