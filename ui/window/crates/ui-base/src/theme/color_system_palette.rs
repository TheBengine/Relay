// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/theme/utils/ColorSystemPalette.ts: the backgrounds, which an instance's colour is fitted to

use super::account_theme::ThemeType;

#[derive(Clone, Copy)]
pub struct ColorFamily {
    pub hue: f64,
    /// Follows the setting for saturation.
    pub saturation: f64,
}
const NEUTRAL_DARK: ColorFamily = ColorFamily { hue: 258.0, saturation: 10.0 };
const NEUTRAL_LIGHT: ColorFamily = ColorFamily { hue: 220.0, saturation: 10.0 };
const LEGACY_DARK: ColorFamily = ColorFamily { hue: 220.0, saturation: 13.0 };

pub struct BrandTint {
    pub surface: &'static str,
    pub rest: i32,
    pub hover: i32,
}

pub struct ThemePalette {
    pub family: ColorFamily,
    range: [f64; 2],
    ease_in: bool,
    /// Name and place from 0 to 1.
    stops: &'static [(&'static str, f64)],
    /// These are the first stop in this theme.
    primary_aliases: &'static [&'static str],
    pub overlay_lightness: f64,
    pub overlay_percent: f64,
    pub brand_tint: BrandTint,
}

const DARK_STOPS: &[(&str, f64)] = &[
    ("--background-primary", 0.0),
    ("--background-secondary", 0.16),
    ("--background-secondary-lighter", 0.22),
    ("--background-secondary-alt", 0.28),
    ("--background-tertiary", 0.4),
    ("--background-channel-header", 0.34),
    ("--guild-list-foreground", 0.38),
    ("--background-header-secondary", 0.5),
    ("--background-header-primary", 0.5),
    ("--background-textarea", 0.3),
    ("--background-header-primary-hover", 0.85),
];
const COAL_STOPS: &[(&str, f64)] = &[
    ("--background-primary", 0.0),
    ("--background-secondary", 0.16),
    ("--background-secondary-alt", 0.28),
    ("--background-tertiary", 0.4),
    ("--background-channel-header", 0.34),
    ("--guild-list-foreground", 0.38),
    ("--background-header-secondary", 0.5),
    ("--background-header-primary", 0.5),
    ("--background-textarea", 0.3),
    ("--background-header-primary-hover", 0.85),
];
const LIGHT_STOPS: &[(&str, f64)] = &[
    ("--background-header-primary-hover", 0.0),
    ("--background-header-primary", 0.12),
    ("--background-header-secondary", 0.2),
    ("--guild-list-foreground", 0.35),
    ("--background-tertiary", 0.42),
    ("--background-channel-header", 0.5),
    ("--background-secondary-alt", 0.63),
    ("--background-secondary", 0.74),
    ("--background-secondary-lighter", 0.83),
    ("--background-textarea", 0.88),
    ("--background-primary", 1.0),
];
const DARK_BRAND_TINT: BrandTint = BrandTint { surface: "--background-secondary", rest: 36, hover: 48 };
const DARK: ThemePalette = ThemePalette {
    family: NEUTRAL_DARK,
    range: [5.0, 24.0],
    ease_in: false,
    stops: DARK_STOPS,
    primary_aliases: &[],
    overlay_lightness: 100.0,
    overlay_percent: 10.0,
    brand_tint: DARK_BRAND_TINT,
};

pub fn theme_palette(theme: ThemeType) -> ThemePalette {
    match theme {
        ThemeType::Dark | ThemeType::System => DARK,
        ThemeType::DarkLegacy => ThemePalette { family: LEGACY_DARK, range: [5.0, 26.0], ..DARK },
        ThemeType::Coal => ThemePalette {
            range: [1.0, 12.0],
            stops: COAL_STOPS,
            primary_aliases: &["--background-secondary", "--background-secondary-lighter"],
            overlay_percent: 8.0,
            ..DARK
        },
        ThemeType::Light => ThemePalette {
            family: NEUTRAL_LIGHT,
            range: [86.0, 98.5],
            ease_in: true,
            stops: LIGHT_STOPS,
            primary_aliases: &[],
            overlay_lightness: 10.0,
            overlay_percent: 10.0,
            brand_tint: BrandTint { surface: "--background-primary", rest: 12, hover: 18 },
        },
    }
}

impl ThemePalette {
    fn lightness(&self, position: f64) -> f64 {
        let eased = if self.ease_in { position * position } else { 1.0 - (1.0 - position) * (1.0 - position) };
        crate::utils::js::round((self.range[0] + (self.range[1] - self.range[0]) * eased) * 1000.0) / 1000.0
    }
    /// The lightness of every background, in the order of the source.
    pub fn stops(&self) -> impl Iterator<Item = f64> + '_ {
        self.stops.iter().map(|(_, position)| self.lightness(*position))
    }
    pub fn lightness_of(&self, name: &str) -> f64 {
        let name = if self.primary_aliases.contains(&name) { "--background-primary" } else { name };
        let position = self.stops.iter().find(|(stop, _)| *stop == name).map_or(0.0, |(_, position)| *position);
        self.lightness(position)
    }
}
