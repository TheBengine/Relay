// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/InstanceBrandColors.ts, without the page about premium

//! The colours that follow from the one colour an instance chose, readable on every background of the theme.

use super::account_theme::ThemeType;
use super::color_system_palette::{theme_palette, ColorFamily};
use crate::utils::js;

pub const INSTANCE_BRAND_VARIABLES: [&str; 13] = [
    "--instance-brand-primary",
    "--instance-brand-secondary",
    "--instance-brand-primary-shade",
    "--instance-brand-primary-light",
    "--instance-brand-primary-foreground",
    "--instance-brand-primary-fill",
    "--instance-brand-primary-light-fill",
    "--instance-text-on-brand-primary",
    "--instance-text-on-brand-primary-light",
    "--instance-brand-tint",
    "--instance-brand-tint-hover",
    "--instance-brand-tint-border",
    "--instance-text-on-brand-tint",
];

const MIN_TEXT_CONTRAST: f64 = 4.5;
const TARGET_CONTRAST: f64 = MIN_TEXT_CONTRAST + 0.05;
const FOREGROUND_SELF_TINT_RATIO: f64 = 15.0;
const FOREGROUND_BRAND_TINT_RATIO: f64 = 22.0;

type Rgb = [f64; 3];
const WHITE: Rgb = [255.0; 3];
const BLACK: Rgb = [0.0; 3];

#[derive(Clone)]
struct Color {
    css: String,
    rgb: Rgb,
}
#[derive(Clone, Copy)]
struct Hsl {
    hue: f64,
    saturation: f64,
    lightness: f64,
}
struct OnColor {
    text: Color,
    fill: Color,
    dark: bool,
}

fn round2(value: f64) -> f64 {
    js::round(value * 100.0) / 100.0 + 0.0
}

/// `#0a1b2c`, small letters only.
fn parse_hex_color(value: &str) -> Option<Rgb> {
    let digits = value.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    Some([number >> 16, number >> 8 & 255, number & 255].map(f64::from))
}

fn rgb_to_hsl(rgb: Rgb) -> Hsl {
    let [r, g, b] = rgb.map(|channel| channel / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta == 0.0 {
        return Hsl { hue: 0.0, saturation: 0.0, lightness: lightness * 100.0 };
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == r {
        ((g - b) / delta) % 6.0
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    Hsl { hue: (hue * 60.0 + 360.0) % 360.0, saturation: saturation * 100.0, lightness: lightness * 100.0 }
}

fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> Rgb {
    let s = saturation.clamp(0.0, 100.0) / 100.0;
    let l = lightness.clamp(0.0, 100.0) / 100.0;
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = (((hue % 360.0) + 360.0) % 360.0) / 60.0;
    let x = chroma * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = l - chroma / 2.0;
    let sector = match h {
        h if h < 1.0 => [chroma, x, 0.0],
        h if h < 2.0 => [x, chroma, 0.0],
        h if h < 3.0 => [0.0, chroma, x],
        h if h < 4.0 => [0.0, x, chroma],
        h if h < 5.0 => [x, 0.0, chroma],
        _ => [chroma, 0.0, x],
    };
    sector.map(|channel| (channel + m) * 255.0)
}

fn mix_rgb(first: Rgb, second: Rgb, first_percent: f64) -> Rgb {
    let ratio = first_percent / 100.0;
    let mix = |n: usize| first[n] * ratio + second[n] * (1.0 - ratio);
    [mix(0), mix(1), mix(2)]
}

fn relative_luminance(rgb: Rgb) -> f64 {
    let [r, g, b] = rgb.map(|channel| {
        let value = js::round(channel) / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast_ratio(first: Rgb, second: Rgb) -> f64 {
    let (a, b) = (relative_luminance(first), relative_luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn hsl_color(color: Hsl) -> Color {
    let (h, s, l) = (round2(color.hue), round2(color.saturation), round2(color.lightness));
    Color { css: format!("hsl({h}, {s}%, {l}%)"), rgb: hsl_to_rgb(h, s, l) }
}
fn rgb_color(rgb: Rgb) -> Color {
    let [r, g, b] = rgb.map(round2);
    Color { css: format!("rgb({r}, {g}, {b})"), rgb: [r, g, b] }
}
fn neutral(lightness: f64) -> Color {
    hsl_color(Hsl { hue: 0.0, saturation: 0.0, lightness })
}

fn resolve_tone(family: ColorFamily, lightness: f64, saturation_factor: f64) -> Rgb {
    hsl_to_rgb(round2(family.hue), round2(family.saturation) * saturation_factor, round2(lightness))
}

/// The backgrounds, and the backgrounds with a selected row on them.
struct Surfaces {
    stops: Vec<Rgb>,
    selected: Vec<Rgb>,
    light: bool,
}

impl Surfaces {
    fn new(theme: ThemeType, saturation_factor: f64) -> Self {
        let palette = theme_palette(theme);
        let overlay = resolve_tone(palette.family, palette.overlay_lightness, saturation_factor);
        let stops: Vec<Rgb> =
            palette.stops().map(|lightness| resolve_tone(palette.family, lightness, saturation_factor)).collect();
        let selected = stops.iter().map(|stop| mix_rgb(overlay, *stop, palette.overlay_percent)).collect();
        let primary = resolve_tone(palette.family, palette.lightness_of("--background-primary"), saturation_factor);
        Self { stops, selected, light: relative_luminance(primary) > 0.5 }
    }

    fn readable(&self, start: Hsl, primary: Rgb) -> Color {
        let tinted = |color: Rgb, ratio: f64| -> Vec<Rgb> {
            self.stops.iter().map(|stop| mix_rgb(color, *stop, ratio)).collect()
        };
        let brand_tints = tinted(primary, FOREGROUND_BRAND_TINT_RATIO);
        shift_lightness(start, !self.light, |color| {
            passes(color.rgb, &self.stops)
                && passes(color.rgb, &self.selected)
                && passes(color.rgb, &tinted(color.rgb, FOREGROUND_SELF_TINT_RATIO))
                && passes(color.rgb, &brand_tints)
        })
    }
}

fn passes(foreground: Rgb, backgrounds: &[Rgb]) -> bool {
    backgrounds.iter().all(|background| contrast_ratio(foreground, *background) >= TARGET_CONTRAST)
}

fn shift_lightness(start: Hsl, lighter: bool, accept: impl Fn(&Color) -> bool) -> Color {
    let initial = hsl_color(start);
    if accept(&initial) {
        return initial;
    }
    let at = |value: f64| hsl_color(Hsl { lightness: value / 100.0, ..start });
    let (step, limit) = if lighter { (100.0, 10000.0) } else { (-100.0, 0.0) };
    let mut failing = js::round(start.lightness * 100.0);
    let mut passing = limit;
    let mut value = failing + step;
    while if lighter { value < limit } else { value > limit } {
        if accept(&at(value)) {
            passing = value;
            break;
        }
        failing = value;
        value += step;
    }
    while (passing - failing).abs() > 1.0 {
        let middle = js::round((passing + failing) / 2.0);
        if accept(&at(middle)) {
            passing = middle;
        } else {
            failing = middle;
        }
    }
    at(passing)
}

fn pick_on_color(background: Rgb) -> OnColor {
    let light = OnColor { text: neutral(98.0), fill: neutral(100.0), dark: false };
    let dark = OnColor { text: neutral(8.0), fill: neutral(8.0), dark: true };
    let on = |rgb| contrast_ratio(rgb, background);
    let best = if on(light.text.rgb) >= on(dark.text.rgb) { light } else { dark };
    if on(best.text.rgb) >= TARGET_CONTRAST {
        return best;
    }
    let dark = on(WHITE) < on(BLACK);
    let pure = rgb_color(if dark { BLACK } else { WHITE });
    OnColor { text: pure.clone(), fill: pure, dark }
}

fn largest_passing_ratio(text: Rgb, primary: Rgb, surface: Rgb, ratio: i32) -> i32 {
    (0..=ratio)
        .rev()
        .find(|ratio| contrast_ratio(text, mix_rgb(primary, surface, f64::from(*ratio))) >= TARGET_CONTRAST)
        .unwrap_or(-1)
}

/// The tint at rest, under the pointer, and the text on both.
fn brand_tint(brand: Hsl, primary: Rgb, theme: ThemeType, light: bool, saturation_factor: f64) -> [Color; 3] {
    let palette = theme_palette(theme);
    let tint = &palette.brand_tint;
    let surface = resolve_tone(palette.family, palette.lightness_of(tint.surface), saturation_factor);
    let mixed = |ratio: i32| rgb_color(mix_rgb(primary, surface, f64::from(ratio)));
    if light {
        let (rest, hover) = (mixed(tint.rest), mixed(tint.hover));
        let text = shift_lightness(brand, false, |color| passes(color.rgb, &[rest.rgb, hover.rgb]));
        return [rest, hover, text];
    }
    let mut best: Option<(i32, i32, Color)> = None;
    for text in [neutral(98.0), neutral(8.0), rgb_color(WHITE), rgb_color(BLACK)] {
        let hover = largest_passing_ratio(text.rgb, primary, surface, tint.hover);
        let rest = largest_passing_ratio(text.rgb, primary, surface, tint.rest).min(hover);
        // The full strength is also the largest sum, so the first largest is the one the source picks.
        if best.as_ref().is_none_or(|(r, h, _)| rest + hover > r + h) {
            best = Some((rest, hover, text));
        }
    }
    let (rest, hover, text) = best.unwrap_or((0, 0, neutral(98.0)));
    [mixed(rest), mixed(hover), text]
}

/// In the order of [`INSTANCE_BRAND_VARIABLES`]; `None` when it is not a colour like `#0a1b2c`.
pub fn instance_brand_variables(theme_color: &str, theme: ThemeType, saturation_factor: f64) -> Option<[String; 13]> {
    let base = rgb_to_hsl(parse_hex_color(theme_color)?);
    let brand = Hsl { saturation: base.saturation * saturation_factor, ..base };
    let primary = hsl_color(brand);
    let on_primary = pick_on_color(primary.rgb);
    let secondary = shift_lightness(
        Hsl { hue: brand.hue, saturation: brand.saturation * (6.0 / 7.0), lightness: brand.lightness * 0.89 },
        on_primary.dark,
        |color| passes(on_primary.text.rgb, &[color.rgb]) && passes(on_primary.fill.rgb, &[color.rgb]),
    );
    let shade = rgb_color(if on_primary.dark { WHITE } else { BLACK });
    let surfaces = Surfaces::new(theme, saturation_factor);
    let foreground = surfaces.readable(brand, primary.rgb);
    let light = surfaces
        .readable(Hsl { lightness: brand.lightness + (100.0 - brand.lightness) * 0.65, ..brand }, primary.rgb);
    let on_light = pick_on_color(light.rgb);
    let [rest, hover, text] = brand_tint(brand, primary.rgb, theme, surfaces.light, saturation_factor);
    Some([
        primary.css,
        secondary.css,
        shade.css,
        light.css,
        foreground.css.clone(),
        on_primary.fill.css,
        on_light.fill.css,
        on_primary.text.css,
        on_light.text.css,
        rest.css,
        hover.css,
        foreground.css,
        text.css,
    ])
}
