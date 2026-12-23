// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/ColorUtils.ts

use base::Str;

fn parts(color: u32) -> [u32; 3] {
    [color >> 16 & 0xff, color >> 8 & 0xff, color & 0xff]
}

/// `#0a0b0c`
pub fn int2hex(color: u32) -> Str {
    format!("#{:06x}", color & 0xff_ffff).into()
}

/// Without `alpha`, the topmost 8 bits of the colour are it.
pub fn int2rgba(color: u32, alpha: Option<f64>) -> Str {
    let [r, g, b] = parts(color);
    let alpha = alpha.unwrap_or(f64::from(color >> 24) / 255.0);
    format!("rgba({r}, {g}, {b}, {alpha})").into()
}

pub fn int2rgb(color: u32) -> Str {
    if color == 0 {
        return Str::Static("rgb(219, 222, 225)");
    }
    let [r, g, b] = parts(color);
    format!("rgb({r}, {g}, {b})").into()
}

/// `black` or `white`, whichever is easier to read on this colour.
pub fn best_contrast_color(color: u32) -> &'static str {
    if color == 0 {
        return "black";
    }
    let [r, g, b] = parts(color).map(|part| {
        let part = f64::from(part) / 255.0;
        if part <= 0.03928 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    if 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5 {
        "black"
    } else {
        "white"
    }
}
