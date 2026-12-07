//! Voice chain: Relay's own microphone polish, written for Relay.
//!
//! Six stages in a fixed order: high-pass, expander, de-esser, EQ, compressor
//! and limiter. Every stage works sample by sample with no lookahead, so the
//! chain adds no delay, allocates nothing while processing and owns no device
//! or thread. The high-pass runs before the noise model (rumble only confuses
//! it); the rest runs after automatic volume, so they see a levelled voice.
//!
//! The filters are standard second-order sections from the textbook
//! bilinear-transform formulas (R. Bristow-Johnson's audio EQ cookbook).
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, SQRT_2};

/// Relay's capture rate. The chain is built for one rate and rebuilt on change.
pub(crate) const RATE: f32 = 48_000.0;

/// A starting point for the chain. Changing any value makes it `Custom`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceChainPreset {
    /// Nothing changes: Relay sounds as it did before the chain existed.
    #[default]
    Off,
    /// Rumble cut, a light compressor and a safety limiter.
    Natural,
    /// Close, even radio sound: all six stages, more presence and control.
    Broadcast,
    /// Steady over game audio: firmer compression and a quieter background.
    Gaming,
    Custom,
}

impl VoiceChainPreset {
    pub(crate) const CHOICES: [Self; 4] = [Self::Off, Self::Natural, Self::Broadcast, Self::Gaming];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Natural => "Natural",
            Self::Broadcast => "Broadcast",
            Self::Gaming => "Gaming",
            Self::Custom => "Custom",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Off => "Your voice as Relay sent it before. No extra processing.",
            Self::Natural => "Cuts rumble and evens out loud moments. Still sounds like you.",
            Self::Broadcast => "Close, clear radio sound with softer S sounds and steady level.",
            Self::Gaming => "Keeps you steady and clear over game audio and music.",
            Self::Custom => "Your own settings.",
        }
    }

    pub(crate) fn settings(self) -> Option<VoiceChainSettings> {
        let off = VoiceChainSettings::default();
        Some(match self {
            Self::Off => off,
            Self::Natural => VoiceChainSettings {
                preset: self,
                high_pass: true,
                high_pass_hz: 80.0,
                compressor: true,
                compressor_threshold_db: -22.0,
                compressor_ratio: 2.0,
                compressor_makeup_db: 2.0,
                limiter: true,
                ..off
            },
            Self::Broadcast => VoiceChainSettings {
                preset: self,
                high_pass: true,
                high_pass_hz: 100.0,
                expander: true,
                expander_threshold_db: -50.0,
                expander_ratio: 2.0,
                de_esser: true,
                de_esser_max_db: 6.0,
                eq: true,
                eq_warmth_db: 2.0,
                eq_mud_db: -2.0,
                eq_presence_db: 3.0,
                eq_air_db: 2.0,
                compressor: true,
                compressor_threshold_db: -24.0,
                compressor_ratio: 3.5,
                compressor_makeup_db: 4.0,
                limiter: true,
                ..off
            },
            Self::Gaming => VoiceChainSettings {
                preset: self,
                high_pass: true,
                high_pass_hz: 100.0,
                expander: true,
                expander_threshold_db: -45.0,
                expander_ratio: 3.0,
                de_esser: true,
                de_esser_max_db: 4.0,
                eq: true,
                eq_mud_db: -2.0,
                eq_presence_db: 4.0,
                compressor: true,
                compressor_threshold_db: -26.0,
                compressor_ratio: 4.0,
                compressor_makeup_db: 5.0,
                limiter: true,
                ..off
            },
            Self::Custom => return None,
        })
    }
}

/// Saved with the audio settings. Old profiles have none and get `Off`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceChainSettings {
    pub preset: VoiceChainPreset,
    /// Removes rumble, desk bumps and fan hum below the cutoff (24 dB/octave).
    pub high_pass: bool,
    pub high_pass_hz: f32,
    /// Lowers breathing and room sound between words, gently.
    pub expander: bool,
    /// Below this level (dBFS), sound is turned down.
    pub expander_threshold_db: f32,
    /// 2 means every dB below the threshold becomes 2 dB.
    pub expander_ratio: f32,
    /// The most it ever turns down, in dB.
    pub expander_range_db: f32,
    /// Softens sharp S and T sounds.
    pub de_esser: bool,
    pub de_esser_hz: f32,
    pub de_esser_max_db: f32,
    pub eq: bool,
    /// Low shelf at 150 Hz.
    pub eq_warmth_db: f32,
    /// Bell at 350 Hz, where a boxy sound sits.
    pub eq_mud_db: f32,
    /// Bell at 3.5 kHz, where words become clear.
    pub eq_presence_db: f32,
    /// High shelf at 10 kHz.
    pub eq_air_db: f32,
    /// Narrows the gap between quiet and loud speech.
    pub compressor: bool,
    pub compressor_threshold_db: f32,
    pub compressor_ratio: f32,
    pub compressor_attack_ms: f32,
    pub compressor_release_ms: f32,
    pub compressor_makeup_db: f32,
    /// Catches laughs, shouts and bumps before they distort.
    pub limiter: bool,
    pub limiter_ceiling_db: f32,
}

impl Default for VoiceChainSettings {
    fn default() -> Self {
        Self {
            preset: VoiceChainPreset::Off,
            high_pass: false,
            high_pass_hz: 80.0,
            expander: false,
            expander_threshold_db: -50.0,
            expander_ratio: 2.0,
            expander_range_db: 15.0,
            de_esser: false,
            de_esser_hz: 6500.0,
            de_esser_max_db: 6.0,
            eq: false,
            eq_warmth_db: 0.0,
            eq_mud_db: 0.0,
            eq_presence_db: 0.0,
            eq_air_db: 0.0,
            compressor: false,
            compressor_threshold_db: -24.0,
            compressor_ratio: 3.0,
            compressor_attack_ms: 8.0,
            compressor_release_ms: 150.0,
            compressor_makeup_db: 3.0,
            limiter: false,
            limiter_ceiling_db: -1.0,
        }
    }
}

impl VoiceChainSettings {
    pub(crate) fn apply_preset(&mut self, preset: VoiceChainPreset) {
        if let Some(settings) = preset.settings() {
            *self = settings;
        }
    }

    /// True when any stage runs.
    pub(crate) fn active(&self) -> bool {
        self.high_pass || self.expander || self.de_esser || self.eq || self.compressor || self.limiter
    }

    /// The preset these values came from, or `Custom` after any change.
    pub(crate) fn matching_preset(&self) -> VoiceChainPreset {
        VoiceChainPreset::CHOICES
            .into_iter()
            .find(|preset| {
                preset
                    .settings()
                    .is_some_and(|values| VoiceChainSettings { preset: self.preset, ..values } == *self)
            })
            .unwrap_or(VoiceChainPreset::Custom)
    }

    /// Bounds every value; a non-finite one falls back to its default.
    pub(crate) fn normalized(mut self) -> Self {
        let d = Self::default();
        fn b(value: f32, fallback: f32, low: f32, high: f32) -> f32 {
            if value.is_finite() { value.clamp(low, high) } else { fallback }
        }
        self.high_pass_hz = b(self.high_pass_hz, d.high_pass_hz, 40.0, 200.0);
        self.expander_threshold_db = b(self.expander_threshold_db, d.expander_threshold_db, -80.0, -20.0);
        self.expander_ratio = b(self.expander_ratio, d.expander_ratio, 1.0, 8.0);
        self.expander_range_db = b(self.expander_range_db, d.expander_range_db, 0.0, 40.0);
        self.de_esser_hz = b(self.de_esser_hz, d.de_esser_hz, 3000.0, 10000.0);
        self.de_esser_max_db = b(self.de_esser_max_db, d.de_esser_max_db, 0.0, 18.0);
        self.eq_warmth_db = b(self.eq_warmth_db, 0.0, -12.0, 12.0);
        self.eq_mud_db = b(self.eq_mud_db, 0.0, -12.0, 12.0);
        self.eq_presence_db = b(self.eq_presence_db, 0.0, -12.0, 12.0);
        self.eq_air_db = b(self.eq_air_db, 0.0, -12.0, 12.0);
        self.compressor_threshold_db = b(self.compressor_threshold_db, d.compressor_threshold_db, -60.0, 0.0);
        self.compressor_ratio = b(self.compressor_ratio, d.compressor_ratio, 1.0, 20.0);
        self.compressor_attack_ms = b(self.compressor_attack_ms, d.compressor_attack_ms, 0.5, 100.0);
        self.compressor_release_ms = b(self.compressor_release_ms, d.compressor_release_ms, 20.0, 1000.0);
        self.compressor_makeup_db = b(self.compressor_makeup_db, d.compressor_makeup_db, 0.0, 24.0);
        self.limiter_ceiling_db = b(self.limiter_ceiling_db, d.limiter_ceiling_db, -12.0, -0.1);
        if self.preset != VoiceChainPreset::Custom && self.matching_preset() == VoiceChainPreset::Custom {
            self.preset = VoiceChainPreset::Custom;
        }
        self
    }
}

fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn gain_to_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-9).log10()
}

/// One-pole smoothing coefficient for a time constant in milliseconds.
fn coefficient(ms: f32) -> f32 {
    1.0 - (-1000.0 / (ms.max(0.01) * RATE)).exp()
}

/// Second-order section, transposed direct form II.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn from_raw(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Self { b: [b0 / a0, b1 / a0, b2 / a0], a: [a1 / a0, a2 / a0], z: [0.0; 2] }
    }

    fn parts(hz: f32, q: f32) -> (f32, f32) {
        let w = 2.0 * PI * hz.clamp(10.0, RATE * 0.45) / RATE;
        (w.cos(), w.sin() / (2.0 * q))
    }

    pub(crate) fn high_pass(hz: f32, q: f32) -> Self {
        let (cos, alpha) = Self::parts(hz, q);
        Self::from_raw((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha)
    }

    pub(crate) fn band_pass(hz: f32, q: f32) -> Self {
        let (cos, alpha) = Self::parts(hz, q);
        Self::from_raw(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos, 1.0 - alpha)
    }

    pub(crate) fn peak(hz: f32, q: f32, db: f32) -> Self {
        let (cos, alpha) = Self::parts(hz, q);
        let a = 10f32.powf(db / 40.0);
        Self::from_raw(1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a)
    }

    fn shelf(hz: f32, db: f32, high: bool) -> Self {
        let (cos, alpha) = Self::parts(hz, 1.0 / SQRT_2);
        let a = 10f32.powf(db / 40.0);
        let root = 2.0 * a.sqrt() * alpha;
        let s = if high { -1.0 } else { 1.0 };
        let (p, m) = (a + 1.0, a - 1.0);
        // Cookbook low/high shelf; `s` flips the sign of the cosine terms.
        Self::from_raw(
            a * (p - s * m * cos + root),
            a * 2.0 * s * (m - s * p * cos),
            a * (p - s * m * cos - root),
            p + s * m * cos + root,
            -2.0 * s * (m + s * p * cos),
            p + s * m * cos - root,
        )
    }

    pub(crate) fn low_shelf(hz: f32, db: f32) -> Self {
        Self::shelf(hz, db, false)
    }

    pub(crate) fn high_shelf(hz: f32, db: f32) -> Self {
        Self::shelf(hz, db, true)
    }

    /// New coefficients, same state: no click when a slider moves.
    fn retune(&mut self, other: Self) {
        self.b = other.b;
        self.a = other.a;
    }

    #[inline]
    pub(crate) fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        // Flush denormals and recover from anything non-finite.
        if !y.is_finite() {
            self.z = [0.0; 2];
            return 0.0;
        }
        if self.z[0].abs() < 1e-20 {
            self.z[0] = 0.0;
        }
        if self.z[1].abs() < 1e-20 {
            self.z[1] = 0.0;
        }
        y
    }

    /// Magnitude response in dB at `hz`, for drawing the EQ curve.
    pub(crate) fn response_db(&self, hz: f32) -> f32 {
        let w = 2.0 * PI * hz / RATE;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let nr = self.b[0] + self.b[1] * c1 + self.b[2] * c2;
        let ni = -(self.b[1] * s1 + self.b[2] * s2);
        let dr = 1.0 + self.a[0] * c1 + self.a[1] * c2;
        let di = -(self.a[0] * s1 + self.a[1] * s2);
        10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).max(1e-20).log10()
    }
}

/// How much each stage turned the voice down in the last block, in dB
/// (positive numbers), for the live meters on the settings page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ChainMeters {
    pub expander_db: f32,
    pub de_esser_db: f32,
    pub compressor_db: f32,
    pub limiter_db: f32,
}

struct Expander {
    envelope: f32,
    gain: f32,
}

struct DeEsser {
    /// A high shelf whose cut follows the detector: a dynamic EQ band.
    shelf: Biquad,
    shelf_db: f32,
    detector: Biquad,
    band: f32,
    full: f32,
    gain: f32,
}

struct Compressor {
    envelope_db: f32,
}

struct Limiter {
    gain: f32,
}

pub(crate) struct VoiceChain {
    settings: VoiceChainSettings,
    high_pass: [Biquad; 2],
    expander: Expander,
    de_esser: DeEsser,
    eq: [Biquad; 4],
    compressor: Compressor,
    limiter: Limiter,
    meters: ChainMeters,
}

/// Q values of a fourth-order Butterworth split into two sections.
pub(crate) const BUTTERWORTH_4: [f32; 2] = [0.541_196_1, 1.306_563];

impl VoiceChain {
    pub(crate) fn new(settings: VoiceChainSettings) -> Self {
        let mut chain = Self {
            settings,
            high_pass: [Biquad::default(); 2],
            expander: Expander { envelope: 0.0, gain: 1.0 },
            de_esser: DeEsser { shelf: Biquad::high_shelf(6500.0, 0.0), shelf_db: 0.0, detector: Biquad::default(), band: 0.0, full: 0.0, gain: 1.0 },
            eq: [Biquad::default(); 4],
            compressor: Compressor { envelope_db: -120.0 },
            limiter: Limiter { gain: 1.0 },
            meters: ChainMeters::default(),
        };
        chain.tune(settings);
        chain
    }

    pub(crate) fn settings(&self) -> VoiceChainSettings {
        self.settings
    }

    pub(crate) fn meters(&self) -> ChainMeters {
        self.meters
    }

    /// Takes new settings without losing filter state, so moving a slider
    /// during a call does not click.
    pub(crate) fn update(&mut self, settings: VoiceChainSettings) {
        if settings != self.settings {
            self.tune(settings);
        }
    }

    fn tune(&mut self, settings: VoiceChainSettings) {
        let s = settings.normalized();
        self.settings = settings;
        for (filter, q) in self.high_pass.iter_mut().zip(BUTTERWORTH_4) {
            filter.retune(Biquad::high_pass(s.high_pass_hz, q));
        }
        self.de_esser.shelf.retune(Biquad::high_shelf(s.de_esser_hz * 0.7, self.de_esser.shelf_db));
        self.de_esser.detector.retune(Biquad::band_pass(s.de_esser_hz, 1.4));
        for (filter, design) in self.eq.iter_mut().zip(Self::eq_bands(&s)) {
            filter.retune(design);
        }
    }

    pub(crate) fn eq_bands(s: &VoiceChainSettings) -> [Biquad; 4] {
        [
            Biquad::low_shelf(150.0, s.eq_warmth_db),
            Biquad::peak(350.0, 1.0, s.eq_mud_db),
            Biquad::peak(3500.0, 0.9, s.eq_presence_db),
            Biquad::high_shelf(10000.0, s.eq_air_db),
        ]
    }

    /// Clears envelopes and filter memory, e.g. after mute or a device change.
    pub(crate) fn reset(&mut self) {
        *self = Self::new(self.settings);
    }

    /// Before the noise model: high-pass only.
    pub(crate) fn process_early(&mut self, samples: &mut [f32]) {
        if !self.settings.high_pass {
            return;
        }
        for sample in samples.iter_mut() {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let first = self.high_pass[0].run(x);
            *sample = self.high_pass[1].run(first);
        }
    }

    /// After automatic volume: expander, de-esser, EQ, compressor, limiter.
    pub(crate) fn process_late(&mut self, samples: &mut [f32]) {
        let s = self.settings.normalized();
        let mut meters = ChainMeters::default();
        if s.expander {
            meters.expander_db = self.expand(samples, &s);
        }
        if s.de_esser {
            meters.de_esser_db = self.de_ess(samples, &s);
        }
        if s.eq {
            for sample in samples.iter_mut() {
                let mut x = if sample.is_finite() { *sample } else { 0.0 };
                for band in self.eq.iter_mut() {
                    x = band.run(x);
                }
                *sample = x;
            }
        }
        if s.compressor {
            meters.compressor_db = self.compress(samples, &s);
        }
        if s.limiter {
            meters.limiter_db = self.limit(samples, &s);
        }
        self.meters = meters;
    }

    fn expand(&mut self, samples: &mut [f32], s: &VoiceChainSettings) -> f32 {
        let (env_attack, env_release) = (coefficient(1.0), coefficient(60.0));
        // Open fast so a word's first sound is not swallowed, close slowly.
        let (open, close) = (coefficient(2.0), coefficient(120.0));
        let floor = db_to_gain(-s.expander_range_db);
        let mut most = 0.0_f32;
        let e = &mut self.expander;
        for sample in samples.iter_mut() {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let level = x.abs();
            let k = if level > e.envelope { env_attack } else { env_release };
            e.envelope += (level - e.envelope) * k;
            let below = s.expander_threshold_db - gain_to_db(e.envelope);
            let target = if below > 0.0 {
                db_to_gain(-below * (s.expander_ratio - 1.0)).max(floor)
            } else {
                1.0
            };
            let k = if target > e.gain { open } else { close };
            e.gain += (target - e.gain) * k;
            *sample = x * e.gain;
            most = most.max(-gain_to_db(e.gain));
        }
        most
    }

    fn de_ess(&mut self, samples: &mut [f32], s: &VoiceChainSettings) -> f32 {
        let (attack, release) = (coefficient(0.5), coefficient(40.0));
        let (down, up) = (coefficient(1.0), coefficient(60.0));
        let floor = db_to_gain(-s.de_esser_max_db);
        let mut most = 0.0_f32;
        let d = &mut self.de_esser;
        for (index, sample) in samples.iter_mut().enumerate() {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            let band = d.detector.run(x).abs();
            let full = x.abs();
            d.band += (band - d.band) * if band > d.band { attack } else { release };
            d.full += (full - d.full) * if full > d.full { attack } else { release };
            // Level-independent: act when the S band carries most of the sound.
            // Ordinary speech keeps it well under half; a sharp S goes above.
            let share = d.band / d.full.max(1e-6);
            let target = if share > 0.45 && d.full > 1e-4 {
                (0.45 / share).powi(2).max(floor)
            } else {
                1.0
            };
            d.gain += (target - d.gain) * if target < d.gain { down } else { up };
            // Turn down only the highs. Retuning every 16 samples (1/3 ms)
            // is smooth enough and keeps the trigonometry cheap.
            if index % 16 == 0 {
                let db = gain_to_db(d.gain);
                if (db - d.shelf_db).abs() > 0.05 {
                    d.shelf_db = db;
                    d.shelf.retune(Biquad::high_shelf(s.de_esser_hz * 0.7, db));
                }
            }
            *sample = d.shelf.run(x);
            most = most.max(-gain_to_db(d.gain));
        }
        most
    }

    fn compress(&mut self, samples: &mut [f32], s: &VoiceChainSettings) -> f32 {
        let (attack, release) = (coefficient(s.compressor_attack_ms), coefficient(s.compressor_release_ms));
        let knee = 6.0;
        let makeup = s.compressor_makeup_db;
        let slope = 1.0 - 1.0 / s.compressor_ratio;
        let mut most = 0.0_f32;
        let c = &mut self.compressor;
        for sample in samples.iter_mut() {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            // Gain computer on the input level, smoothed in the dB domain.
            let over = gain_to_db(x.abs()) - s.compressor_threshold_db;
            let reduction = if over <= -knee / 2.0 {
                0.0
            } else if over >= knee / 2.0 {
                over * slope
            } else {
                slope * (over + knee / 2.0).powi(2) / (2.0 * knee)
            };
            let k = if reduction > c.envelope_db { attack } else { release };
            c.envelope_db += (reduction - c.envelope_db) * k;
            let applied = c.envelope_db.max(0.0);
            *sample = x * db_to_gain(makeup - applied);
            most = most.max(applied);
        }
        most
    }

    fn limit(&mut self, samples: &mut [f32], s: &VoiceChainSettings) -> f32 {
        let ceiling = db_to_gain(s.limiter_ceiling_db);
        let release = coefficient(80.0);
        let mut most = 0.0_f32;
        let l = &mut self.limiter;
        for sample in samples.iter_mut() {
            let x = if sample.is_finite() { *sample } else { 0.0 };
            // Instant reduction, smooth recovery; no lookahead, so no delay.
            let needed = ceiling / x.abs().max(1e-9);
            l.gain = (l.gain + (1.0 - l.gain) * release).min(needed).min(1.0);
            *sample = (x * l.gain).clamp(-ceiling, ceiling);
            most = most.max(-gain_to_db(l.gain));
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
        (0..(RATE * seconds) as usize)
            .map(|i| (i as f32 * hz * 2.0 * PI / RATE).sin() * amplitude)
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt()
    }

    /// RMS of the second half, after filters and envelopes have settled.
    fn settled(samples: &[f32]) -> f32 {
        rms(&samples[samples.len() / 2..])
    }

    fn only(change: impl Fn(&mut VoiceChainSettings)) -> VoiceChain {
        let mut s = VoiceChainSettings::default();
        change(&mut s);
        VoiceChain::new(s)
    }

    #[test]
    fn off_changes_nothing_and_adds_no_delay() {
        let mut chain = VoiceChain::new(VoiceChainSettings::default());
        let input = tone(440.0, 0.3, 0.1);
        let mut out = input.clone();
        chain.process_early(&mut out);
        chain.process_late(&mut out);
        assert_eq!(out, input);
        assert!(!VoiceChainSettings::default().active());
    }

    #[test]
    fn high_pass_removes_rumble_and_keeps_voice() {
        let mut chain = only(|s| s.high_pass = true);
        let mut rumble = tone(30.0, 0.3, 1.0);
        let mut voice = tone(300.0, 0.3, 1.0);
        chain.process_early(&mut rumble);
        chain.reset();
        chain.process_early(&mut voice);
        assert!(settled(&rumble) < 0.3 / SQRT_2 * 0.02, "rumble {}", settled(&rumble));
        assert!(settled(&voice) > 0.3 / SQRT_2 * 0.95, "voice {}", settled(&voice));
    }

    #[test]
    fn expander_lowers_quiet_room_sound_but_not_speech() {
        let mut quiet = tone(500.0, 0.001, 1.0); // about -63 dBFS
        let mut loud = tone(500.0, 0.1, 1.0);
        let mut chain = only(|s| s.expander = true);
        chain.process_late(&mut quiet);
        assert!(chain.meters().expander_db > 10.0);
        chain.reset();
        chain.process_late(&mut loud);
        assert!((settled(&loud) - 0.1 / SQRT_2).abs() < 0.001);
        // Never more than the range.
        let mut silence_ish = tone(500.0, 0.00001, 1.0);
        chain.reset();
        chain.process_late(&mut silence_ish);
        assert!(chain.meters().expander_db <= 15.01);
    }

    #[test]
    fn de_esser_softens_hiss_but_leaves_vowels() {
        let mut s_sound = tone(7000.0, 0.2, 0.5);
        let mut vowel: Vec<f32> = tone(250.0, 0.2, 0.5)
            .iter()
            .zip(tone(7000.0, 0.01, 0.5))
            .map(|(a, b)| a + b)
            .collect();
        let before = settled(&vowel);
        let mut chain = only(|s| s.de_esser = true);
        chain.process_late(&mut s_sound);
        assert!(settled(&s_sound) < 0.2 / SQRT_2 * db_to_gain(-4.0), "{}", settled(&s_sound));
        chain.reset();
        chain.process_late(&mut vowel);
        assert!((settled(&vowel) - before).abs() < before * 0.01);
    }

    #[test]
    fn eq_bands_move_what_they_say() {
        let s = VoiceChainSettings { eq_presence_db: 6.0, eq_mud_db: -4.0, eq_warmth_db: 3.0, eq_air_db: -3.0, ..Default::default() };
        let [warmth, mud, presence, air] = VoiceChain::eq_bands(&s);
        assert!((presence.response_db(3500.0) - 6.0).abs() < 0.1);
        assert!((mud.response_db(350.0) + 4.0).abs() < 0.1);
        assert!((warmth.response_db(30.0) - 3.0).abs() < 0.3);
        assert!((air.response_db(20000.0) + 3.0).abs() < 0.5);
        assert!(presence.response_db(100.0).abs() < 0.3);
        assert!(air.response_db(500.0).abs() < 0.1 && warmth.response_db(5000.0).abs() < 0.1);
        // Flat EQ is transparent.
        let flat = VoiceChain::eq_bands(&VoiceChainSettings::default());
        for hz in [50.0, 350.0, 3500.0, 12000.0] {
            assert!(flat.iter().all(|b| b.response_db(hz).abs() < 0.01));
        }
    }

    #[test]
    fn compressor_narrows_the_range_between_quiet_and_loud() {
        let mut quiet = tone(400.0, 0.03, 1.0); // about -33 dBFS RMS
        let mut loud = tone(400.0, 0.5, 1.0); // about -9 dBFS RMS
        let gap_before = gain_to_db(settled(&loud) / settled(&quiet));
        let mut chain = only(|s| { s.compressor = true; s.compressor_makeup_db = 0.0; });
        chain.process_late(&mut quiet);
        chain.reset();
        chain.process_late(&mut loud);
        assert!(chain.meters().compressor_db > 6.0);
        let gap_after = gain_to_db(settled(&loud) / settled(&quiet));
        assert!(gap_after < gap_before - 8.0, "{gap_before} -> {gap_after}");
    }

    #[test]
    fn limiter_never_passes_the_ceiling() {
        let mut chain = only(|s| s.limiter = true);
        let ceiling = db_to_gain(-1.0);
        let mut laugh = tone(800.0, 1.8, 0.2);
        laugh.extend([f32::NAN, f32::INFINITY, -7.0]);
        chain.process_late(&mut laugh);
        assert!(laugh.iter().all(|x| x.is_finite() && x.abs() <= ceiling + 1e-6));
        assert!(chain.meters().limiter_db > 4.0);
        // Ordinary speech below the ceiling passes untouched.
        chain.reset();
        let input = tone(800.0, 0.5, 0.1);
        let mut out = input.clone();
        chain.process_late(&mut out);
        assert_eq!(out, input);
    }

    #[test]
    fn every_preset_is_bounded_finite_and_recognised() {
        for preset in VoiceChainPreset::CHOICES {
            let s = preset.settings().unwrap();
            assert_eq!(s.normalized(), s, "{preset:?} is not already in bounds");
            assert_eq!(s.matching_preset(), preset);
            let mut chain = VoiceChain::new(s);
            let mut noise: Vec<f32> = (0..48_000u32)
                .map(|i| ((i.wrapping_mul(2_654_435_761) >> 8) as f32 / 16_777_216.0 - 0.5) * 3.0)
                .collect();
            chain.process_early(&mut noise);
            chain.process_late(&mut noise);
            assert!(noise.iter().all(|x| x.is_finite()));
            if s.limiter {
                assert!(noise.iter().all(|x| x.abs() <= db_to_gain(-1.0) + 1e-6));
            }
        }
        let mut changed = VoiceChainPreset::Natural.settings().unwrap();
        changed.compressor_ratio = 6.0;
        assert_eq!(changed.normalized().preset, VoiceChainPreset::Custom);
        let wild = VoiceChainSettings { high_pass_hz: f32::NAN, compressor_ratio: 1e9, ..Default::default() }.normalized();
        assert_eq!(wild.high_pass_hz, 80.0);
        assert_eq!(wild.compressor_ratio, 20.0);
    }

    #[test]
    fn moving_a_slider_mid_call_keeps_filter_state() {
        let mut chain = only(|s| { s.eq = true; s.eq_presence_db = 3.0; });
        let mut a = tone(3500.0, 0.2, 0.1);
        chain.process_late(&mut a);
        let mut next = chain.settings();
        next.eq_presence_db = 4.0;
        chain.update(next);
        let mut b = tone(3500.0, 0.2, 0.01);
        chain.process_late(&mut b);
        // No jump to silence or a burst at the boundary.
        assert!(b[..48].iter().all(|x| x.abs() < 0.4));
    }
}
