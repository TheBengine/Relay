// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme_settings/editor/CssColorFormat.ts

//! Reads any colour of CSS, and writes one the way the old one was written.

use std::cell::RefCell;
use view::prelude::*;
use view::web::{CanvasRenderingContext2d, HtmlCanvasElement};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

fn computed_color(value: &str) -> Option<String> {
    thread_local!(static PROBE: RefCell<Option<HtmlElement>> = const { RefCell::new(None) });
    let probe = PROBE.with_borrow_mut(|probe| {
        probe.get_or_insert_with(|| {
            let probe: HtmlElement = dom::document().create_element("span").expect("a span").unchecked_into();
            let _ = probe.set_attribute("aria-hidden", "true");
            let _ = probe.style().set_property_with_priority("display", "none", "important");
            probe
        }).clone()
    });
    if !probe.is_connected() {
        let _ = dom::document().document_element()?.append_child(&probe);
    }
    let _ = probe.style().remove_property("color");
    let _ = probe.style().set_property_with_priority("color", value, "important");
    if probe.style().get_property_value("color").unwrap_or_default().is_empty() {
        return None;
    }
    dom::window().get_computed_style(&probe).ok()??.get_property_value("color").ok()
}
fn canvas_color(value: &str) -> Option<Rgba> {
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas").ok()?.unchecked_into();
    canvas.set_width(1);
    canvas.set_height(1);
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.unchecked_into();
    context.set_fill_style_str("#000");
    context.set_fill_style_str(value);
    context.fill_rect(0.0, 0.0, 1.0, 1.0);
    let data = context.get_image_data(0.0, 0.0, 1.0, 1.0).ok()?.data();
    Some(Rgba { r: data[0].into(), g: data[1].into(), b: data[2].into(), a: 1.0 })
}

/// `rgb(1, 2, 3)` and `rgba(1, 2, 3, 0.5)`, as the browser says them.
fn legacy(computed: &str) -> Option<Rgba> {
    let (name, body) = computed.strip_suffix(')')?.split_once('(')?;
    let parts: Option<Vec<f64>> = body.split(',').map(|part| part.trim().parse().ok()).collect();
    match parts.filter(|_| name == "rgb" || name == "rgba")?[..] {
        [r, g, b] => Some(Rgba { r, g, b, a: 1.0 }),
        [r, g, b, a] => Some(Rgba { r, g, b, a }),
        _ => None,
    }
}

pub fn parse_css_color(value: &str) -> Option<Rgba> {
    let computed = computed_color(value.trim())?;
    if let Some(color) = legacy(&computed) {
        return Some(color);
    }
    let alpha = computed.strip_suffix(')').and_then(|color| color.rsplit_once('/')).and_then(|(color, alpha)| {
        let alpha = alpha.trim();
        let number: f64 = alpha.strip_suffix('%').unwrap_or(alpha).parse().ok()?;
        Some((format!("{})", color.trim_end()), if alpha.ends_with('%') { number / 100.0 } else { number }))
    });
    match alpha {
        Some((opaque, a)) => canvas_color(&opaque).map(|color| Rgba { a, ..color }),
        None => canvas_color(&computed),
    }
}

fn round(value: f64, digits: i32) -> f64 {
    let factor = 10f64.powi(digits);
    // Never "-0".
    (value * factor + 0.5).floor() / factor + 0.0
}
fn to_hex(channel: f64) -> String {
    format!("{:02x}", round(channel.clamp(0.0, 255.0), 0) as u8)
}
fn format_hex(color: Rgba) -> String {
    let alpha = if color.a < 1.0 { to_hex(color.a * 255.0) } else { String::new() };
    format!("#{}{}{}{alpha}", to_hex(color.r), to_hex(color.g), to_hex(color.b))
}
/// With its last two digits always, as the colour picker wants it.
pub fn to_hex_alpha(color: Rgba) -> String {
    format!("#{}{}{}{}", to_hex(color.r), to_hex(color.g), to_hex(color.b), to_hex(color.a * 255.0))
}
pub fn to_hex_color(value: &str) -> Option<String> {
    parse_css_color(value).map(format_hex)
}

fn rgb_to_hsl(color: Rgba) -> [f64; 3] {
    let [red, green, blue] = [color.r, color.g, color.b].map(|channel| channel / 255.0);
    let (max, min) = (red.max(green).max(blue), red.min(green).min(blue));
    let lightness = (max + min) / 2.0;
    let delta = max - min;
    if delta == 0.0 {
        return [0.0, 0.0, lightness * 100.0];
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if max == red {
        (green - blue) / delta % 6.0
    } else if max == green {
        (blue - red) / delta + 2.0
    } else {
        (red - green) / delta + 4.0
    };
    [(hue * 60.0 + 360.0) % 360.0, saturation * 100.0, lightness * 100.0]
}
fn rgb_to_oklab(color: Rgba) -> [f64; 3] {
    let [red, green, blue] = [color.r, color.g, color.b].map(|channel| {
        let value = channel / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
    let m = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
    let s = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

/// In the notation of `original`; hex for those that are only read.
pub fn format_css_color(color: Rgba, original: &str) -> String {
    let legacy = original.contains(',');
    let alpha = if color.a >= 1.0 { String::new() } else { format!(" / {}%", round(color.a * 100.0, 1)) };
    let legacy_alpha = if color.a >= 1.0 { String::new() } else { format!(", {}", round(color.a, 3)) };
    let a = if color.a < 1.0 { "a" } else { "" };
    let original = original.trim().to_lowercase();
    let name = original.split_once('(').map_or("", |(name, _)| name);
    let hue = |hue: f64| round(hue, 1);
    match name {
        "rgb" | "rgba" => {
            let [r, g, b] = [color.r, color.g, color.b].map(|channel| round(channel, 0));
            if legacy { format!("rgb{a}({r}, {g}, {b}{legacy_alpha})") } else { format!("rgb({r} {g} {b}{alpha})") }
        }
        "hsl" | "hsla" => {
            let [h, s, l] = rgb_to_hsl(color).map(hue);
            if legacy { format!("hsl{a}({h}, {s}%, {l}%{legacy_alpha})") } else { format!("hsl({h} {s}% {l}%{alpha})") }
        }
        "hwb" => {
            let white = color.r.min(color.g).min(color.b) / 255.0 * 100.0;
            let black = (1.0 - color.r.max(color.g).max(color.b) / 255.0) * 100.0;
            format!("hwb({} {}% {}%{alpha})", hue(rgb_to_hsl(color)[0]), round(white, 1), round(black, 1))
        }
        "oklch" => {
            let [l, a, b] = rgb_to_oklab(color);
            let chroma = a.hypot(b);
            let angle = if chroma < 0.0001 { 0.0 } else { (b.atan2(a).to_degrees() + 360.0) % 360.0 };
            format!("oklch({}% {} {}{alpha})", round(l * 100.0, 1), round(chroma, 3), hue(angle))
        }
        "oklab" => {
            let [l, a, b] = rgb_to_oklab(color);
            format!("oklab({}% {} {}{alpha})", round(l * 100.0, 1), round(a, 3), round(b, 3))
        }
        _ => format_hex(color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_keeps_its_notation() {
        let color = Rgba { r: 255.0, g: 128.0, b: 0.0, a: 0.5 };
        let written = |original| format_css_color(color, original);
        assert_eq!(written("#fff"), "#ff800080");
        assert_eq!(written("red"), "#ff800080");
        assert_eq!(written("rgb(1, 2, 3)"), "rgba(255, 128, 0, 0.5)");
        assert_eq!(written("rgb(1 2 3)"), "rgb(255 128 0 / 50%)");
        assert_eq!(written("hsl(1 2% 3%)"), "hsl(30.1 100% 50% / 50%)");
        assert_eq!(written("hwb(1 2% 3%)"), "hwb(30.1 0% 0% / 50%)");
        let red = Rgba { r: 255.0, g: 0.0, b: 0.0, a: 1.0 };
        assert_eq!(format_css_color(red, "oklch(1% 0 0)"), "oklch(62.8% 0.258 29.2)");
        assert_eq!(format_css_color(red, "oklab(1% 0 0)"), "oklab(62.8% 0.225 0.126)");
        assert_eq!(legacy("rgba(1, 2, 3, 0.25)"), Some(Rgba { r: 1.0, g: 2.0, b: 3.0, a: 0.25 }));
    }
}
