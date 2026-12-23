// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/NagbarTones.ts

// Only the tones of the bars that Relay shows.

use view::Str;

#[derive(Clone, PartialEq, Debug)]
pub struct NagbarTone {
    pub background_color: Str,
    pub text_color: Str,
}
const fn tone(background_color: &'static str, text_color: &'static str) -> NagbarTone {
    NagbarTone { background_color: Str::Static(background_color), text_color: Str::Static(text_color) }
}

pub const NEUTRAL: NagbarTone = tone("#4e5058", "#ffffff");
pub const MAINTENANCE: NagbarTone = tone("#4285f4", "#ffffff");
pub const BRAND: NagbarTone = tone("var(--brand-primary)", "var(--text-on-brand-primary)");
pub const VOICE: NagbarTone = tone("#15803d", "#ffffff");
pub const STREAMER: NagbarTone = tone("#5865f2", "#ffffff");
pub const ENCODER: NagbarTone = tone("#b45309", "#ffffff");
