// SPDX-License-Identifier: AGPL-3.0-or-later
// After Color of react-stately, as far as the picker needs it

use base::time::{local_number, system_locale};
use ui_base::utils::js;

fn to_fixed(value: f64) -> f64 {
    js::round(value * 100.0) / 100.0
}

/// `snapValueToStep`, for steps of 1 and 0.01.
pub(super) fn snap(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let precise = |value: f64| if step < 1.0 { js::round(value * 1000.0) / 1000.0 } else { value };
    let remainder = (value - min) % step;
    let near = if remainder.abs() * 2.0 >= step {
        value + remainder.signum() * (step - remainder.abs())
    } else {
        value - remainder
    };
    precise(precise(near).max(min).min(max))
}

/// Red, green and blue from 0 to 255, alpha from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rgb {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Hsl {
    pub hue: f64,
    pub saturation: f64,
    pub lightness: f64,
    pub alpha: f64,
}
/// Hue from 0 to 360, saturation and brightness from 0 to 100, alpha from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hsb {
    pub hue: f64,
    pub saturation: f64,
    pub brightness: f64,
    pub alpha: f64,
}

fn numbers(text: &str) -> Option<Vec<f64>> {
    text.split(',').map(|part| part.trim().trim_end_matches('%').parse().ok()).collect()
}
fn inside<'a>(value: &'a str, names: [&str; 2]) -> Option<&'a str> {
    names.iter().find_map(|name| value.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')'))
}
fn hue_of(hue: f64) -> f64 {
    if hue == 360.0 { hue } else { hue.rem_euclid(360.0) }
}

/// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `hsb()` and `hsl()` with commas.
pub fn parse_color(value: &str) -> Option<Hsb> {
    if let Some(digits) = value.strip_prefix('#') {
        let digits: Vec<f64> = digits.chars().map(|digit| digit.to_digit(16).map(f64::from)).collect::<Option<_>>()?;
        let bytes: Vec<f64> = match digits.len() {
            3 | 4 => digits.iter().map(|digit| digit * 17.0).collect(),
            6 | 8 => digits.chunks(2).map(|pair| pair.iter().fold(0.0, |sum, digit| sum * 16.0 + digit)).collect(),
            _ => return None,
        };
        let [red, green, blue, rest @ ..] = bytes.as_slice() else { return None };
        let alpha = rest.first().map_or(1.0, |alpha| alpha / 255.0);
        return Some(Rgb { red: *red, green: *green, blue: *blue, alpha }.to_hsb());
    }
    let read = |names| {
        let parts = numbers(inside(value, names)?)?;
        let [a, b, c, rest @ ..] = parts.as_slice() else { return None };
        Some((*a, *b, *c, rest.first().map_or(1.0, |alpha| alpha.clamp(0.0, 1.0))))
    };
    let byte = |value: f64| value.clamp(0.0, 255.0);
    let percent = |value: f64| value.clamp(0.0, 100.0);
    if let Some((red, green, blue, alpha)) = read(["rgba", "rgb"]) {
        return Some(Rgb { red: byte(red), green: byte(green), blue: byte(blue), alpha }.to_hsb());
    }
    if let Some((hue, saturation, brightness, alpha)) = read(["hsba", "hsb"]) {
        return Some(Hsb { hue: hue_of(hue), saturation: percent(saturation), brightness: percent(brightness), alpha });
    }
    let (hue, saturation, lightness, alpha) = read(["hsla", "hsl"])?;
    Some(Hsl { hue: hue_of(hue), saturation: percent(saturation), lightness: percent(lightness), alpha }.to_hsb())
}

impl Rgb {
    fn to_hsb(self) -> Hsb {
        let (red, green, blue) = (self.red / 255.0, self.green / 255.0, self.blue / 255.0);
        let brightness = red.max(green).max(blue);
        let chroma = brightness - red.min(green).min(blue);
        let saturation = if brightness == 0.0 { 0.0 } else { chroma / brightness };
        let hue = if chroma == 0.0 {
            0.0
        } else if brightness == red {
            ((green - blue) / chroma + if green < blue { 6.0 } else { 0.0 }) / 6.0
        } else if brightness == green {
            ((blue - red) / chroma + 2.0) / 6.0
        } else {
            ((red - green) / chroma + 4.0) / 6.0
        };
        Hsb {
            hue: to_fixed(hue * 360.0),
            saturation: to_fixed(saturation * 100.0),
            brightness: to_fixed(brightness * 100.0),
            alpha: self.alpha,
        }
    }
    fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red as u8, self.green as u8, self.blue as u8)
    }
    /// Lightness, chroma and hue.
    fn to_oklch(self) -> (f64, f64, f64) {
        let linear = |byte: f64| {
            let value = byte / 255.0;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        let times = |m: [[f64; 3]; 3], [x, y, z]: [f64; 3]| m.map(|[a, b, c]| a * x + b * y + c * z);
        let xyz = times(
            [
                [506752.0 / 1228815.0, 87881.0 / 245763.0, 12673.0 / 70218.0],
                [87098.0 / 409605.0, 175762.0 / 245763.0, 12673.0 / 175545.0],
                [7918.0 / 409605.0, 87881.0 / 737289.0, 1001167.0 / 1053270.0],
            ],
            [linear(self.red), linear(self.green), linear(self.blue)],
        );
        let lms = times(
            [
                [0.819022437996703, 0.3619062600528904, -0.1288737815209879],
                [0.0329836539323885, 0.9292868615863434, 0.0361446663506424],
                [0.0481771893596242, 0.2642395317527308, 0.6335478284694309],
            ],
            xyz,
        );
        let [lightness, a, b] = times(
            [
                [0.210454268309314, 0.7936177747023054, -0.0040720430116193],
                [1.9779985324311684, -2.42859224204858, 0.450593709617411],
                [0.0259040424655478, 0.7827717124575296, -0.8086757549230774],
            ],
            lms.map(f64::cbrt),
        );
        let hue = b.atan2(a).to_degrees();
        (lightness, a.hypot(b), if hue >= 0.0 { hue } else { hue + 360.0 })
    }
}

impl Hsl {
    pub fn css(self) -> String {
        let (saturation, lightness) = (to_fixed(self.saturation), to_fixed(self.lightness));
        format!("hsla({}, {saturation}%, {lightness}%, {})", self.hue, self.alpha)
    }
    fn to_hsb(self) -> Hsb {
        let (saturation, lightness) = (self.saturation / 100.0, self.lightness / 100.0);
        let brightness = lightness + saturation * lightness.min(1.0 - lightness);
        let saturation = if brightness == 0.0 { 0.0 } else { 2.0 * (1.0 - lightness / brightness) };
        Hsb {
            hue: to_fixed(self.hue),
            saturation: to_fixed(saturation * 100.0),
            brightness: to_fixed(brightness * 100.0),
            alpha: self.alpha,
        }
    }
    fn to_rgb(self) -> Rgb {
        let (saturation, lightness) = (self.saturation / 100.0, self.lightness / 100.0);
        let a = saturation * lightness.min(1.0 - lightness);
        let part = |n: f64| {
            let k = (n + self.hue / 30.0) % 12.0;
            js::round((lightness - a * (k - 3.0).min(9.0 - k).min(1.0).max(-1.0)) * 255.0)
        };
        Rgb { red: part(0.0), green: part(8.0), blue: part(4.0), alpha: self.alpha }
    }
}

impl Hsb {
    fn to_hsl(self) -> Hsl {
        let (saturation, brightness) = (self.saturation / 100.0, self.brightness / 100.0);
        let lightness = brightness * (1.0 - saturation / 2.0);
        let saturation = if lightness == 0.0 || lightness == 1.0 {
            0.0
        } else {
            (brightness - lightness) / lightness.min(1.0 - lightness)
        };
        Hsl {
            hue: to_fixed(self.hue),
            saturation: to_fixed(saturation * 100.0),
            lightness: to_fixed(lightness * 100.0),
            alpha: self.alpha,
        }
    }
    fn to_rgb(self) -> Rgb {
        let (saturation, brightness) = (self.saturation / 100.0, self.brightness / 100.0);
        let part = |n: f64| {
            let k = (n + self.hue / 60.0) % 6.0;
            js::round((brightness - saturation * brightness * k.min(4.0 - k).min(1.0).max(0.0)) * 255.0)
        };
        Rgb { red: part(5.0), green: part(3.0), blue: part(1.0), alpha: self.alpha }
    }
    pub fn css(self) -> String {
        self.to_hsl().css()
    }
    /// `#RRGGBB`
    pub fn hex(self) -> String {
        self.to_rgb().hex()
    }
    /// `#RRGGBBAA`
    pub fn hexa(self) -> String {
        format!("{}{:02X}", self.hex(), js::round(self.alpha * 255.0) as u8)
    }
    /// The hue alone, at its fullest.
    pub(super) fn pure_hue(self) -> Hsl {
        Hsl { hue: hue_of(self.hue), saturation: 100.0, lightness: 50.0, alpha: 1.0 }
    }

    /// How the colour is called, `dark vibrant cyan blue`.
    pub(super) fn name(self) -> String {
        let (lightness, chroma, hue) = self.to_rgb().to_oklch();
        if lightness > 0.999 {
            return "white".into();
        } else if lightness < 0.001 {
            return "black".into();
        }
        let (hue, lightness) = hue_name(lightness, chroma, hue);
        let chroma = match chroma {
            c if (GRAY_THRESHOLD..=0.1).contains(&c) => if lightness >= 0.7 { "pale" } else { "grayish" },
            c if c >= 0.15 => "vibrant",
            _ => "",
        };
        let lightness = match lightness {
            l if l < 0.3 => "very dark",
            l if l < MAX_DARK_LIGHTNESS => "dark",
            l if l < 0.7 => "",
            l if l < 0.85 => "light",
            _ => "very light",
        };
        let words: Vec<&str> = [lightness, chroma, &hue].into_iter().filter(|word| !word.is_empty()).collect();
        words.join(" ")
    }
    pub(super) fn hue_name(self) -> String {
        let (lightness, chroma, hue) = self.pure_hue().to_rgb().to_oklch();
        hue_name(lightness, chroma, hue).0
    }
}

pub(super) fn percent(share: f64) -> String {
    local_number(share, &system_locale(), "{\"style\":\"percent\"}")
}
pub(super) fn degrees(hue: f64) -> String {
    local_number(hue, &system_locale(), "{\"style\":\"unit\",\"unit\":\"degree\",\"unitDisplay\":\"narrow\"}")
}

const GRAY_THRESHOLD: f64 = 0.001;
const MAX_DARK_LIGHTNESS: f64 = 0.55;
const ORANGE_LIGHTNESS_THRESHOLD: f64 = 0.68;
const YELLOW_GREEN_LIGHTNESS_THRESHOLD: f64 = 0.85;
const OKLCH_HUES: [(f64, &str); 11] = [
    (0.0, "pink"),
    (15.0, "red"),
    (48.0, "orange"),
    (94.0, "yellow"),
    (135.0, "green"),
    (175.0, "cyan"),
    (264.0, "blue"),
    (284.0, "purple"),
    (320.0, "magenta"),
    (349.0, "pink"),
    (360.0, "pink"),
];

/// The name of a hue, and the lightness by which the rest of the name goes.
fn hue_name(mut lightness: f64, chroma: f64, hue: f64) -> (String, f64) {
    if chroma < GRAY_THRESHOLD {
        return ("gray".into(), lightness);
    }
    let around = OKLCH_HUES.windows(2).find_map(|pair| match pair {
        [from, to] if (from.0..to.0).contains(&hue) => Some((*from, *to)),
        _ => None,
    });
    let Some(((from, mut name), (to, next))) = around else { return ("pink".into(), lightness) };
    if name == "orange" {
        if lightness < ORANGE_LIGHTNESS_THRESHOLD {
            name = "brown";
        } else {
            lightness = lightness - ORANGE_LIGHTNESS_THRESHOLD + MAX_DARK_LIGHTNESS;
        }
    }
    if hue > from + (to - from) / 2.0 && name != next {
        return (format!("{name} {next}"), lightness);
    }
    if name == "yellow" && lightness < YELLOW_GREEN_LIGHTNESS_THRESHOLD {
        name = "yellow green";
    }
    (name.into(), lightness)
}
