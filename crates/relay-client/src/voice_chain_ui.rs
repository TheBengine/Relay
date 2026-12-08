//! Settings → Voice & Video → Voice chain: presets, one card per stage with an
//! on/off switch, a live "turning down" meter and sliders behind "Adjust".
use super::*;
use crate::settings_ui as controls;
use crate::voice_chain::{Biquad, BUTTERWORTH_4, ChainMeters, VoiceChain, VoiceChainPreset, VoiceChainSettings};

/// Stage order as processed. Each meter reads from `ChainMeters`.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    HighPass,
    Expander,
    DeEsser,
    Eq,
    Compressor,
    Limiter,
}

impl Stage {
    const ALL: [Self; 6] = [
        Self::HighPass,
        Self::Expander,
        Self::DeEsser,
        Self::Eq,
        Self::Compressor,
        Self::Limiter,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::HighPass => "Rumble filter",
            Self::Expander => "Quiet between words",
            Self::DeEsser => "Soften S sounds",
            Self::Eq => "Tone",
            Self::Compressor => "Even out volume",
            Self::Limiter => "Peak limiter",
        }
    }

    fn body(self) -> &'static str {
        match self {
            Self::HighPass => "Removes low hum, desk bumps and breath pops that no voice needs.",
            Self::Expander => "Gently lowers breathing and room sound in the gaps.",
            Self::DeEsser => "Tames sharp S, T and hiss sounds.",
            Self::Eq => "Shape warmth, clarity and brightness.",
            Self::Compressor => "Keeps quiet and loud speech closer together, so you stay clear over game audio.",
            Self::Limiter => "Catches laughs and shouts before they distort.",
        }
    }

    fn enabled(self, s: &mut VoiceChainSettings) -> &mut bool {
        match self {
            Self::HighPass => &mut s.high_pass,
            Self::Expander => &mut s.expander,
            Self::DeEsser => &mut s.de_esser,
            Self::Eq => &mut s.eq,
            Self::Compressor => &mut s.compressor,
            Self::Limiter => &mut s.limiter,
        }
    }

    fn reduction(self, meters: &ChainMeters) -> Option<f32> {
        match self {
            Self::HighPass | Self::Eq => None,
            Self::Expander => Some(meters.expander_db),
            Self::DeEsser => Some(meters.de_esser_db),
            Self::Compressor => Some(meters.compressor_db),
            Self::Limiter => Some(meters.limiter_db),
        }
    }
}

impl RelayApp {
    pub(super) fn voice_chain_page(&mut self, ui: &mut egui::Ui) {
        self.microphone_preview_ui(ui);
        controls::divider(ui);
        controls::section_heading(
            ui,
            "Voice chain",
            "Polish how you sound, like a streaming setup. Every stage works instantly, so it adds no delay.",
        );
        let before = self.prefs.audio.voice_chain;
        let chain = &mut self.prefs.audio.voice_chain;
        let mut preset = chain.preset;
        for option in VoiceChainPreset::CHOICES {
            let label = if option == VoiceChainPreset::Natural {
                "Natural (recommended)"
            } else {
                option.label()
            };
            controls::radio_value(ui, ("voice-chain-preset", option.label()), &mut preset, option, label, option.description());
        }
        if preset == VoiceChainPreset::Custom {
            controls::description(ui, "Custom: you changed a preset. Pick one above to start again from it.");
        }
        if preset != chain.preset {
            chain.apply_preset(preset);
        }

        let meters = self.media.as_ref().and_then(MediaEngine::voice_chain_meters);
        let live = meters.is_some();
        ui.add_space(crate::appearance::SPACE_4);
        controls::nav_group(ui, "STAGES");
        if !live {
            controls::description(ui, "Start Listen to Myself or join a call to see each stage working.");
        }
        ui.add_space(crate::appearance::SPACE_2);
        for stage in Stage::ALL {
            stage_card(ui, stage, chain, meters.as_ref());
            ui.add_space(crate::appearance::SPACE_2);
        }

        *chain = chain.normalized();
        let after = *chain;
        // Heard live in a running call; Save Changes keeps it, Reset or closing restores.
        if after != before && self.voice_channel.is_some() {
            if let Some(media) = &self.media {
                media.preview_gate(&self.prefs.audio);
            }
        }
        if live {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}

fn stage_card(ui: &mut egui::Ui, stage: Stage, s: &mut VoiceChainSettings, meters: Option<&ChainMeters>) {
    egui::Frame::none()
        .fill(ui.visuals().faint_bg_color)
        .rounding(crate::appearance::RADIUS_LG)
        .inner_margin(Margin::symmetric(crate::appearance::SPACE_3, 4.0))
        .show(ui, |ui| {
            controls::switch_row(ui, ("voice-chain-stage", stage.title()), stage.title(), stage.body(), stage.enabled(s));
            if !*stage.enabled(s) {
                return;
            }
            if let Some(db) = meters.and_then(|m| stage.reduction(m)) {
                reduction_meter(ui, db);
            }
            if matches!(stage, Stage::HighPass | Stage::Eq) {
                response_curve(ui, s, stage);
            }
            egui::CollapsingHeader::new("Adjust")
                .id_source(("voice-chain-adjust", stage.title()))
                .show(ui, |ui| stage_sliders(ui, stage, s));
            ui.add_space(4.0);
        });
}

fn stage_sliders(ui: &mut egui::Ui, stage: Stage, s: &mut VoiceChainSettings) {
    let slider = |ui: &mut egui::Ui, label: &str, body: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str| {
        controls::slider_f32(ui, ("voice-chain", label), label, body, value, range, suffix);
    };
    match stage {
        Stage::HighPass => slider(ui, "Cutoff", "Higher removes more low sound. 80–100 Hz suits most voices.", &mut s.high_pass_hz, 40.0..=200.0, " Hz"),
        Stage::Expander => {
            slider(ui, "Threshold", "Sound below this level is turned down.", &mut s.expander_threshold_db, -80.0..=-20.0, " dB");
            slider(ui, "Strength", "How quickly it turns down below the threshold.", &mut s.expander_ratio, 1.0..=8.0, ":1");
            slider(ui, "Most reduction", "It never turns down more than this.", &mut s.expander_range_db, 0.0..=40.0, " dB");
        }
        Stage::DeEsser => {
            slider(ui, "Frequency", "Where your S sounds sit. Lower for deeper voices.", &mut s.de_esser_hz, 3000.0..=10000.0, " Hz");
            slider(ui, "Most reduction", "How much a sharp S can be softened.", &mut s.de_esser_max_db, 0.0..=18.0, " dB");
        }
        Stage::Eq => {
            slider(ui, "Warmth", "Low end, around 150 Hz.", &mut s.eq_warmth_db, -12.0..=12.0, " dB");
            slider(ui, "Boxiness", "Lower it if you sound boxy or muffled (around 350 Hz).", &mut s.eq_mud_db, -12.0..=12.0, " dB");
            slider(ui, "Clarity", "Raise it so words cut through (around 3.5 kHz).", &mut s.eq_presence_db, -12.0..=12.0, " dB");
            slider(ui, "Air", "Brightness above 10 kHz.", &mut s.eq_air_db, -12.0..=12.0, " dB");
        }
        Stage::Compressor => {
            slider(ui, "Threshold", "Speech above this level is turned down.", &mut s.compressor_threshold_db, -60.0..=0.0, " dB");
            slider(ui, "Ratio", "Higher keeps your level steadier.", &mut s.compressor_ratio, 1.0..=20.0, ":1");
            slider(ui, "Attack", "How fast it reacts to a louder sound.", &mut s.compressor_attack_ms, 0.5..=100.0, " ms");
            slider(ui, "Release", "How fast it lets go afterwards.", &mut s.compressor_release_ms, 20.0..=1000.0, " ms");
            slider(ui, "Makeup gain", "Brings the overall level back up.", &mut s.compressor_makeup_db, 0.0..=24.0, " dB");
        }
        Stage::Limiter => slider(ui, "Ceiling", "Nothing goes louder than this.", &mut s.limiter_ceiling_db, -12.0..=-0.1, " dB"),
    }
}

/// "Turning down 4 dB" with a bar that fills toward 24 dB.
fn reduction_meter(ui: &mut egui::Ui, db: f32) {
    let db = if db.is_finite() { db.max(0.0) } else { 0.0 };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(240.0), 6.0), Sense::hover());
        ui.painter().rect_filled(rect, 3.0, ui.visuals().widgets.inactive.bg_fill);
        let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * (db / 24.0).min(1.0), rect.height()));
        ui.painter().rect_filled(fill, 3.0, c_accent());
        let text = if db < 0.5 { "Not working right now".to_owned() } else { format!("Turning down {db:.0} dB") };
        ui.label(RichText::new(text).color(c_muted()));
    });
}

/// The rumble filter and tone together, from 20 Hz to 20 kHz on a log scale.
fn response_curve(ui: &mut egui::Ui, s: &VoiceChainSettings, stage: Stage) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, crate::appearance::RADIUS_MD, ui.visuals().extreme_bg_color);
    let range_db = 15.0;
    let y = |db: f32| rect.center().y - (db.clamp(-range_db, range_db) / range_db) * (rect.height() / 2.0 - 4.0);
    painter.line_segment([Pos2::new(rect.left(), y(0.0)), Pos2::new(rect.right(), y(0.0))], Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color));
    let mut sections: Vec<Biquad> = Vec::new();
    if stage == Stage::HighPass || s.high_pass {
        sections.extend(BUTTERWORTH_4.map(|q| Biquad::high_pass(s.high_pass_hz, q)));
    }
    if stage == Stage::Eq || s.eq {
        sections.extend(VoiceChain::eq_bands(s));
    }
    let points: Vec<Pos2> = (0..=120)
        .map(|i| {
            let t = i as f32 / 120.0;
            let hz = 20.0 * 1000f32.powf(t);
            let db: f32 = sections.iter().map(|b| b.response_db(hz)).sum();
            Pos2::new(rect.left() + t * rect.width(), y(db))
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(2.0_f32, c_accent())));
    for (hz, label) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
        let x = rect.left() + (hz / 20.0_f32).log10() / 3.0 * rect.width();
        painter.text(Pos2::new(x, rect.bottom() - 2.0), egui::Align2::CENTER_BOTTOM, label, FontId::proportional(12.0), c_muted());
    }
    response.on_hover_text("How the rumble filter and tone change your voice, from low (left) to high (right).");
}
