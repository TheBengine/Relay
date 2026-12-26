//! Persisted, bounded settings for the native audio engine.
use serde::{Deserialize, Serialize};

/// Opt-in gain controller; existing profiles keep Relay's current behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum AutomaticVolumeModel {
    #[default]
    Relay = 0,
    Sonora = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum TransmissionMode {
    Continuous = 0,
    #[default]
    VoiceActivation = 1,
    PushToTalk = 2,
}

/// Enhanced adds click removal and voice isolation to RNNoise; Standard is
/// RNNoise alone, as before; Studio is DPDFNet, which also removes music and
/// other voices at 60 ms (`docs/audio-studio-level-20261030.md`). Quality and
/// Balanced are FastEnhancer, Benjamin's picks in a blind listening test
/// (`docs/audio-low-delay-models-20261225.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum NoiseModel {
    #[default]
    Enhanced = 0,
    Standard = 1,
    Studio = 2,
    WebRtc = 3,
    RnNoiseThenWebRtc = 4,
    WebRtcThenRnNoise = 5,
    DeepFilter3 = 6,
    DeepFilter3LowLatency = 7,
    Gtcrn = 8,
    RnNoiseNew = 9,
    DpdfNet8 = 10,
    DpdfNet2 = 11,
    Quality = 12,
    Balanced = 13,
}

impl NoiseModel {
    pub(crate) fn from_u32(value: u32) -> Self {
        match value {
            1 => Self::Standard,
            2 => Self::Studio,
            3 => Self::WebRtc,
            4 => Self::RnNoiseThenWebRtc,
            5 => Self::WebRtcThenRnNoise,
            6 => Self::DeepFilter3,
            7 => Self::DeepFilter3LowLatency,
            8 => Self::Gtcrn,
            9 => Self::RnNoiseNew,
            10 => Self::DpdfNet8,
            11 => Self::DpdfNet2,
            12 => Self::Quality,
            13 => Self::Balanced,
            _ => Self::Enhanced,
        }
    }

    pub(crate) fn suppression_ms_for(self, packet_samples: usize) -> u32 {
        if let Some(model) = self.comparison() {
            let handoff = packet_samples.div_ceil(480).clamp(1, 20) * 480;
            return ((model.delay_samples() + handoff) as u32).div_ceil(48);
        }
        let samples = match self {
            Self::Enhanced | Self::Standard => nnnoiseless::DenoiseState::FRAME_SIZE,
            Self::Studio => crate::dpdfnet::DELAY_SAMPLES,
            Self::Quality => crate::fastenhancer::Variant::Quality.delay_samples(),
            Self::Balanced => crate::fastenhancer::Variant::Balanced.delay_samples(),
            Self::WebRtc => 335,
            Self::RnNoiseThenWebRtc | Self::WebRtcThenRnNoise => 815,
            _ => unreachable!("comparison models handled above"),
        };
        (samples as u32).div_ceil(48)
    }

    pub(crate) const RECOMMENDED: Self = Self::Enhanced;
    pub(crate) const ALL: [Self; 14] = [Self::Enhanced, Self::Balanced, Self::Quality, Self::Standard, Self::Studio,
        Self::WebRtc, Self::RnNoiseThenWebRtc, Self::WebRtcThenRnNoise,
        Self::DeepFilter3, Self::DeepFilter3LowLatency, Self::Gtcrn, Self::RnNoiseNew,
        Self::DpdfNet8, Self::DpdfNet2];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Enhanced => "Enhanced · Recommended",
            Self::Balanced => "Balanced · FastEnhancer small",
            Self::Quality => "Quality · FastEnhancer mix90",
            Self::Standard => "RNNoise · Standard",
            Self::Studio => "Studio · Automatic",
            Self::WebRtc => "WebRTC noise suppression",
            Self::RnNoiseThenWebRtc => "RNNoise → WebRTC",
            Self::WebRtcThenRnNoise => "WebRTC → RNNoise",
            Self::DeepFilter3 => "DeepFilterNet 3",
            Self::DeepFilter3LowLatency => "DeepFilterNet 3 · Low latency",
            Self::Gtcrn => "GTCRN · 16 kHz",
            Self::RnNoiseNew => "RNNoise · Newer model",
            Self::DpdfNet8 => "DPDFNet 8 · Exact model",
            Self::DpdfNet2 => "DPDFNet 2 · Exact model",
        }
    }
    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Enhanced => "The current recommended sound: RNNoise with Relay's click removal and voice isolation.",
            Self::Balanced => "Between Enhanced and Quality: a clearer voice than Enhanced, with less processor power than Quality. Switches to RNNoise if this PC cannot keep up.",
            Self::Quality => "The cleanest voice of the choices with a short delay. Switches to Balanced, then RNNoise, if this PC cannot keep up.",
            Self::Standard => "RNNoise alone, without Relay's extra click removal.",
            Self::Studio => "Automatically switches between DPDFNet 8, DPDFNet 2 and RNNoise if this PC cannot keep up. Use an exact model below for comparisons.",
            Self::WebRtc => "WebRTC's high-strength noise filter, without extra gain or echo processing.",
            Self::RnNoiseThenWebRtc => "RNNoise first, then WebRTC's high-strength noise filter.",
            Self::WebRtcThenRnNoise => "WebRTC's high-strength noise filter first, then RNNoise.",
            Self::DeepFilter3 => "DeepFilterNet 3 with its original settings. Compare voice clarity and background music.",
            Self::DeepFilter3LowLatency => "DeepFilterNet 3's separate low-latency model, with its original settings.",
            Self::Gtcrn => "A lightweight 16 kHz model. The comparison includes sample-rate conversion; high frequencies are reduced.",
            Self::RnNoiseNew => "The newer native RNNoise model, separate from the RNNoise used in Enhanced.",
            Self::DpdfNet8 => "The full Studio model, kept fixed so you can hear exactly this model.",
            Self::DpdfNet2 => "The smaller Studio model, kept fixed so you can compare its sound and speed.",
        }
    }
    /// False for the comparison models a release does not carry
    /// (DeepFilterNet 3 and GTCRN need the `model-lab` feature).
    pub(crate) fn is_built_in(self) -> bool {
        match self.comparison() {
            Some(crate::audio_model_lab::Model::External(model)) => model.is_built_in(),
            _ => true,
        }
    }
    pub(crate) fn comparison(self) -> Option<crate::audio_model_lab::Model> {
        use crate::audio_model_lab::Model;
        use relay_audio_models::Model as External;
        Some(match self {
            Self::DeepFilter3 => Model::External(External::DeepFilter3),
            Self::DeepFilter3LowLatency => Model::External(External::DeepFilter3LowLatency),
            Self::Gtcrn => Model::External(External::Gtcrn),
            Self::RnNoiseNew => Model::External(External::RnNoiseNew),
            Self::DpdfNet8 => Model::Dpdf(crate::dpdfnet::Variant::Eight),
            Self::DpdfNet2 => Model::Dpdf(crate::dpdfnet::Variant::Two),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatencyMode {
    Adaptive,
    LowLatency,
    Balanced,
    Custom,
}

/// One factory for the native voice path and its settings timing model.
#[cfg(test)]
pub(crate) fn make_voice_encoder(bitrate_kbps: u32) -> Result<opus::Encoder, opus::Error> {
    make_voice_encoder_with_recovery(bitrate_kbps, false)
}

pub(crate) fn make_voice_encoder_with_recovery(
    bitrate_kbps: u32,
    recovery: bool,
) -> Result<opus::Encoder, opus::Error> {
    let mut encoder = opus::Encoder::new(
        relay_protocol::AUDIO_SAMPLE_RATE,
        opus::Channels::Mono,
        if recovery {
            opus::Application::Voip
        } else {
            opus::Application::LowDelay
        },
    )?;
    encoder.set_bitrate(opus::Bitrate::Bits((bitrate_kbps * 1000) as i32))?;
    encoder.set_inband_fec(recovery)?;
    // Explicit resilience preference, not an estimate of the other person's
    // receiving loss. Incoming counters cannot tell us outgoing packet loss.
    encoder.set_packet_loss_perc(if recovery { 10 } else { 0 })?;
    Ok(encoder)
}

/// A conservative timing budget for a voice path with these settings at both ends.
/// Receive targets are budgets, not a mandatory wait after every packet. Device,
/// network, scheduling and DSP execution time cannot be inferred from preferences.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceDelayBudget {
    pub capture_ms: f32,
    pub suppression_ms: u32,
    pub speech_start_ms: f32,
    pub codec_ms: Option<f32>,
    pub playback_ms: f32,
    pub receive_min_ms: u32,
    pub receive_max_ms: u32,
    /// "Clean up what I hear": the model on the incoming audio.
    pub incoming_cleanup_ms: f32,
}

impl VoiceDelayBudget {
    pub fn total_ms(self) -> Option<(f32, f32)> {
        let outgoing = self.capture_ms
            + self.suppression_ms as f32
            + self.speech_start_ms
            + self.codec_ms?
            + self.playback_ms
            + self.incoming_cleanup_ms;
        Some((
            outgoing + self.receive_min_ms as f32,
            outgoing + self.receive_max_ms as f32,
        ))
    }

    pub fn label(self) -> String {
        match self.total_ms() {
            Some((low, high)) if low == high => format!("{low:.1} ms"),
            Some((low, high)) => format!("{low:.1}–{high:.1} ms"),
            None => "Estimate unavailable".into(),
        }
    }
}

/// "Help others hear me through brief network losses": Opus speech redundancy
/// in 10 and 20 ms packets, exact copies of the previous two frames in 2.5
/// and 5 ms packets (which have no Opus FEC). Automatic turns it on while the
/// loss measured on incoming voice, or reported by a listener on ours, is
/// above 2 % and off again after a clean minute.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LossRecovery {
    Off,
    #[default]
    Automatic,
    Always,
}

impl LossRecovery {
    /// Whether the encoder should carry Opus FEC now. `high_loss` is the
    /// automatic decision; shorter packets never carry it.
    pub(crate) fn active(self, high_loss: bool, packet_samples: usize) -> bool {
        packet_samples >= 480
            && match self {
                Self::Off => false,
                Self::Automatic => high_loss,
                Self::Always => true,
            }
    }

    /// Whether packets should carry copies of earlier frames now (before the
    /// check that the listeners can use them). From 10 ms they back up FEC on
    /// loss that comes in runs; below 10 ms they are the recovery itself, so
    /// they follow the choice like FEC does: on measured loss of any kind
    /// with Automatic, always with Always, never with Off.
    pub(crate) fn copies(self, high_loss: bool, loss_runs: bool, packet_samples: usize) -> bool {
        match self {
            Self::Off => false,
            Self::Always if packet_samples < 480 => true,
            _ if packet_samples < 480 => high_loss || loss_runs,
            _ => loss_runs,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// None uses the system default. Explicit device names must still exist.
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub microphone_gain: f32,
    pub playback_volume: f32,
    pub transmission: TransmissionMode,
    /// RMS amplitude in normalized PCM, after gain and optional noise suppression.
    pub activation_threshold: f32,
    /// None migrates the old factory threshold to automatic sensitivity,
    /// while retaining an older user's custom manual threshold.
    pub automatic_sensitivity: Option<bool>,
    pub automatic_microphone_volume: bool,
    pub automatic_volume_model: AutomaticVolumeModel,
    /// Passive, local speech probability only; never controls transmission.
    pub compare_silero_vad: bool,
    pub activation_hold_ms: u32,
    /// Voice-activation fade-in when the gate opens (0 = instant).
    pub activation_attack_ms: u32,
    /// Voice-activation fade-out after the hold time (0 = hard cut).
    pub activation_release_ms: u32,
    /// Retain 10 ms (one whole packet minimum) before the Voice Activity gate opens.
    pub preserve_speech_start: bool,
    pub bitrate_kbps: u32,
    /// Speech redundancy in every packet ("Always"); inactive for packets
    /// shorter than 10 ms. Kept under its old name so saved profiles keep it.
    pub recover_packet_loss: bool,
    /// When `recover_packet_loss` is off: Automatic (true) or Off (false).
    pub automatic_loss_recovery: bool,
    /// Opus audio per transmitted packet: 5, 10 or 20 milliseconds.
    pub packet_ms: u32,
    /// Keep the legacy integer preference for older profiles. This selects 120 samples.
    pub ultra_short_packets: bool,
    /// Absent in older files, which keep their explicit duration.
    #[serde(default)]
    pub automatic_packets: bool,
    /// Explicit opt-in because direct peers learn each other's network address.
    pub direct_voice_enabled: bool,
    /// Explicit opt-in: let an approved local voice gateway help carry this call's voice.
    /// Off by default. It is only ever used after a measured full voice path.
    #[serde(default)]
    pub local_voice_gateways: bool,
    /// Prefer the smallest supported Windows shared-mode audio period.
    pub low_latency_device: bool,
    pub overlay_enabled: bool,
    pub overlay_x: f32,
    pub overlay_y: f32,
    pub ducking_enabled: bool,
    pub ducking_volume: f32,
    pub priority_enabled: bool,
    pub priority_volume: f32,
    pub whisper_enabled: bool,
    /// Carry voice over the TLS WebSocket while UDP cannot get through. On in
    /// new profiles: the tunnel opens only while the UDP link is down and
    /// closes when it returns. A saved choice is kept.
    pub tcp_fallback_enabled: bool,
    /// Best-effort voice traffic classification; drivers/routers may ignore it.
    pub voice_qos: bool,
    /// Initial receive jitter buffer. Larger values tolerate arrival jitter at extra latency.
    pub jitter_ms: u32,
    /// `Default` and new profiles use automatic timing per speaker (10 ms,
    /// up to 80 ms for uneven arrival); old files that omit this field stay
    /// manual, and a saved manual choice is kept.
    #[serde(default)]
    pub adaptive_jitter: bool,
    pub noise_suppression: bool,
    /// Which suppressor runs while noise suppression is on.
    pub noise_model: NoiseModel,
    /// Strength of Enhanced suppression.
    pub noise_strength: crate::click_suppression::NoiseStrength,
    /// A saved noise model this build does not carry, replaced by Enhanced
    /// when the settings were loaded (`normalized`); the settings page says
    /// so. Never saved.
    #[serde(skip)]
    pub removed_noise_model: Option<NoiseModel>,
    /// Experimental native AEC. The reference is only Relay's actual speaker output.
    pub echo_cancellation: bool,
    pub echo_delay_ms: u32,
    pub sounds_enabled: bool,
    pub sound_volume: f32,
    pub event_sounds: crate::sound_customization::EventSounds,
    /// Push-to-talk keeps the microphone open this long after the key is
    /// released (0..=2000 ms), so the last word is not cut off.
    pub push_to_talk_release_ms: u32,
    /// High-pass, expander, de-esser, EQ, compressor and limiter on the
    /// microphone (`voice_chain`). Off in profiles saved before it existed.
    pub voice_chain: crate::voice_chain::VoiceChainSettings,
    /// "Make everyone the same volume": level each person you hear toward
    /// the same loudness, before their own volume.
    pub level_voices: bool,
    /// "Clean up what I hear": remove noise from incoming voices (adds
    /// 67.5 ms to what you hear).
    pub clean_incoming: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            microphone_gain: 1.5,
            playback_volume: 1.0,
            transmission: TransmissionMode::VoiceActivation,
            activation_threshold: 0.02,
            automatic_sensitivity: None,
            automatic_microphone_volume: true,
            automatic_volume_model: AutomaticVolumeModel::Relay,
            compare_silero_vad: false,
            activation_hold_ms: 200,
            activation_attack_ms: 5,
            activation_release_ms: 80,
            preserve_speech_start: true,
            bitrate_kbps: 96,
            recover_packet_loss: false,
            automatic_loss_recovery: true,
            packet_ms: 10,
            ultra_short_packets: false,
            automatic_packets: false,
            direct_voice_enabled: false,
            local_voice_gateways: false,
            low_latency_device: true,
            overlay_enabled: false,
            overlay_x: 24.0,
            overlay_y: 24.0,
            ducking_enabled: false,
            ducking_volume: 0.3,
            priority_enabled: false,
            priority_volume: 0.3,
            whisper_enabled: false,
            tcp_fallback_enabled: true,
            voice_qos: true,
            jitter_ms: 10,
            adaptive_jitter: true,
            noise_suppression: true,
            noise_model: NoiseModel::Enhanced,
            noise_strength: crate::click_suppression::NoiseStrength::default(),
            removed_noise_model: None,
            echo_cancellation: false,
            echo_delay_ms: 40,
            sounds_enabled: true,
            sound_volume: 0.25,
            event_sounds: Default::default(),
            push_to_talk_release_ms: 200,
            level_voices: true,
            clean_incoming: false,
            voice_chain: Default::default(),
        }
    }
}

/// A call shortcut commits only its explicit choice. Other editor fields remain
/// pending until Save changes, including capture mode and selected devices.
pub(crate) fn quick_audio_change(
    applied: &AudioSettings,
    edited: &mut AudioSettings,
    change: impl Fn(&mut AudioSettings),
) -> AudioSettings {
    let mut next = applied.clone();
    change(&mut next);
    change(edited);
    next.normalized()
}

/// A failed stream may roll back its latency mode, never the chosen endpoints.
pub(crate) fn restore_device_selection(
    settings: &mut AudioSettings,
    attempted: &AudioSettings,
    restored: &AudioSettings,
) {
    if settings.low_latency_device == attempted.low_latency_device {
        settings.low_latency_device = restored.low_latency_device;
    }
}

/// A zero volume is independent of the call's mute/deafen controls. Explain
/// that local cause before asking the other person to troubleshoot their mic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocalVolumeIssue {
    Output,
    Microphone,
}

impl LocalVolumeIssue {
    pub(crate) fn current(settings: &AudioSettings, muted: bool, deafened: bool) -> Option<Self> {
        if deafened {
            None
        } else if settings.playback_volume <= 0.0 {
            Some(Self::Output)
        } else if !muted && settings.microphone_gain <= 0.0 {
            Some(Self::Microphone)
        } else {
            None
        }
    }

    /// Called only by the explicit recovery button. Other audio preferences,
    /// selected devices, and the call's mute/deafen state remain unchanged.
    pub(crate) fn restore(self, settings: &mut AudioSettings) {
        match self {
            Self::Output => settings.playback_volume = AudioSettings::default().playback_volume,
            Self::Microphone => settings.microphone_gain = AudioSettings::new_profile().microphone_gain,
        }
    }
}

impl AudioSettings {
    /// What a brand-new profile starts with (first start, "Reset voice and
    /// video settings", and the reset buttons in the new interface). These are
    /// the maintainer's own tuned settings (12 Dec 2026): input volume 130 %,
    /// 128 kbps, automatic packets, an automatic receive buffer per speaker that
    /// starts at 10 ms and grows only for uneven arrival (up to 80 ms), echo
    /// cancellation on, and the Natural voice chain plus "Quiet between words"
    /// and "Soften S sounds". Devices and push-to-talk stay personal.
    ///
    /// Only new profiles get these. A saved profile keeps every value it
    /// stored, and fields missing from an older file still come from
    /// `Default`, so nobody's sound changes without them choosing it.
    pub fn new_profile() -> Self {
        let mut settings = Self {
            microphone_gain: 1.3,
            bitrate_kbps: 128,
            adaptive_jitter: true,
            jitter_ms: 10,
            echo_cancellation: true,
            ..Self::default()
        };
        settings.automatic_packets = true;
        settings
            .voice_chain
            .apply_preset(crate::voice_chain::VoiceChainPreset::Natural);
        settings.voice_chain.expander = true;
        settings.voice_chain.de_esser = true;
        settings.voice_chain = settings.voice_chain.normalized();
        settings
    }

    /// "Reset voice and video settings": everything a brand-new profile starts
    /// with, so the voice chain goes back to Natural, not Off.
    pub(crate) fn reset_to_new_profile(&mut self) {
        *self = Self::new_profile();
    }

    /// Relay 2.0.1 to 2.0.7 gave every new profile 2.5 ms packets and a fixed
    /// 10 ms receive buffer. Over the internet that drops voice which arrives a
    /// little unevenly, and sends 400 packets a second. Moves a profile that
    /// still has exactly those values to today's automatic ones, and says
    /// whether it did. Everything else in the profile stays as it is.
    pub(crate) fn leave_first_timing(&mut self) -> bool {
        let first = self.packet_samples() == 120
            && !self.automatic_packets
            && !self.adaptive_jitter
            && self.jitter_ms == 10
            && self.bitrate_kbps == 128;
        if first {
            let new = Self::new_profile();
            self.packet_ms = new.packet_ms;
            self.ultra_short_packets = new.ultra_short_packets;
            self.automatic_packets = new.automatic_packets;
            self.adaptive_jitter = new.adaptive_jitter;
        }
        first
    }

    pub fn automatic_sensitivity(&self) -> bool {
        self.automatic_sensitivity
            .unwrap_or(self.activation_threshold == 0.02)
    }

    pub fn packet_samples(&self) -> usize {
        // Conservative initial value until the capture callback runs.
        if self.automatic_packets {
            return 480;
        }
        if self.ultra_short_packets {
            120
        } else {
            match self.packet_ms {
                5 => 240,
                20 => 960,
                _ => 480,
            }
        }
    }

    pub fn loss_recovery(&self) -> LossRecovery {
        match (self.recover_packet_loss, self.automatic_loss_recovery) {
            (true, _) => LossRecovery::Always,
            (false, true) => LossRecovery::Automatic,
            (false, false) => LossRecovery::Off,
        }
    }

    pub fn set_loss_recovery(&mut self, choice: LossRecovery) {
        self.recover_packet_loss = choice == LossRecovery::Always;
        self.automatic_loss_recovery = choice != LossRecovery::Off;
    }

    /// Recovery from the first packet of a call: Always only. Automatic
    /// starts without it and switches on measured loss.
    pub fn loss_recovery_enabled(&self) -> bool {
        self.recover_packet_loss && self.packet_samples() >= 480
    }

    pub fn packet_duration_ms(&self) -> f32 {
        self.packet_samples() as f32 / 48.0
    }

    pub fn set_packet_samples(&mut self, samples: usize) {
        self.automatic_packets = false;
        self.ultra_short_packets = samples == 120;
        self.packet_ms = match samples {
            120 | 240 => 5,
            960 => 20,
            _ => 10,
        };
    }

    pub fn voice_delay_budget(&self) -> VoiceDelayBudget {
        let settings = self.clone().normalized();
        let needs_dsp = settings.noise_suppression
            || (settings.automatic_microphone_volume
                && settings.automatic_volume_model == AutomaticVolumeModel::Sonora);
        #[cfg(feature = "native-rtc")]
        let needs_dsp = needs_dsp || settings.echo_cancellation;
        // Query the actual linked Opus implementation once; never open audio devices.
        static CODEC_MS: [std::sync::OnceLock<Option<f32>>; 2] =
            [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
        let recovery = settings.loss_recovery_enabled();
        let codec_ms = *CODEC_MS[usize::from(recovery)].get_or_init(|| {
            let mut encoder = make_voice_encoder_with_recovery(64, recovery).ok()?;
            let samples = encoder.get_lookahead().ok()?;
            (samples >= 0)
                .then_some(samples as f32 * 1000.0 / relay_protocol::AUDIO_SAMPLE_RATE as f32)
        });
        VoiceDelayBudget {
            capture_ms: if needs_dsp {
                settings.packet_duration_ms().max(10.0)
            } else {
                settings.packet_duration_ms()
            },
            // RNNoise's overlap/add synthesis retains one 480-sample block;
            // DPDFNet looks four blocks ahead, adds its own overlap/add, and
            // its thread hands each block back one block later.
            suppression_ms: if settings.noise_suppression {
                settings.noise_model.suppression_ms_for(settings.packet_samples())
            } else {
                0
            },
            speech_start_ms: if settings.preserve_speech_start
                && settings.transmission == TransmissionMode::VoiceActivation
            {
                settings.packet_duration_ms().max(10.0)
            } else {
                0.0
            },
            codec_ms,
            playback_ms: crate::voice_output::reserve_samples(None) as f32 / 48.0
                + crate::voice_output::FILTER_DELAY_MS,
            receive_min_ms: if settings.adaptive_jitter {
                crate::adaptive_audio::MIN_DELAY_MS
            } else {
                settings.jitter_ms
            },
            receive_max_ms: if settings.adaptive_jitter {
                crate::adaptive_audio::MAX_DELAY_MS
            } else {
                settings.jitter_ms
            },
            incoming_cleanup_ms: if settings.clean_incoming {
                crate::receive_level::CLEANUP_DELAY_MS
            } else {
                0.0
            },
        }
    }

    pub fn voice_delay_budget_for_output(&self, period_ms: Option<f32>) -> VoiceDelayBudget {
        let mut budget = self.voice_delay_budget();
        budget.playback_ms = crate::voice_output::reserve_samples(period_ms) as f32 / 48.0
            + crate::voice_output::FILTER_DELAY_MS;
        budget
    }

    pub fn latency_mode(&self) -> LatencyMode {
        if self.adaptive_jitter {
            return LatencyMode::Adaptive;
        }
        match self.jitter_ms {
            10 => LatencyMode::LowLatency,
            40 => LatencyMode::Balanced,
            _ => LatencyMode::Custom,
        }
    }

    pub fn set_latency_mode(&mut self, mode: LatencyMode) {
        self.adaptive_jitter = mode == LatencyMode::Adaptive;
        self.jitter_ms = match mode {
            LatencyMode::Adaptive => 10,
            LatencyMode::LowLatency => 10,
            LatencyMode::Balanced => 40,
            LatencyMode::Custom => self.jitter_ms.clamp(5, 120).div_ceil(5) * 5,
        };
    }

    pub fn normalized(mut self) -> Self {
        let defaults = Self::default();
        fn bounded(value: f32, fallback: f32, low: f32, high: f32) -> f32 {
            if value.is_finite() {
                value.clamp(low, high)
            } else {
                fallback
            }
        }
        self.microphone_gain = bounded(self.microphone_gain, defaults.microphone_gain, 0.0, 4.0);
        self.playback_volume = bounded(self.playback_volume, defaults.playback_volume, 0.0, 2.0);
        self.activation_threshold = bounded(
            self.activation_threshold,
            defaults.activation_threshold,
            0.001,
            0.5,
        );
        self.overlay_x = bounded(self.overlay_x, defaults.overlay_x, 0.0, 16000.0);
        self.overlay_y = bounded(self.overlay_y, defaults.overlay_y, 0.0, 16000.0);
        self.ducking_volume = bounded(self.ducking_volume, defaults.ducking_volume, 0.0, 1.0);
        self.priority_volume = bounded(self.priority_volume, defaults.priority_volume, 0.0, 1.0);
        self.sound_volume = bounded(self.sound_volume, defaults.sound_volume, 0.0, 1.0);
        self.event_sounds.normalize();
        self.activation_hold_ms = self.activation_hold_ms.min(1000);
        self.activation_attack_ms = self
            .activation_attack_ms
            .min(crate::voice_gate::MAX_ATTACK_MS);
        self.activation_release_ms = self
            .activation_release_ms
            .min(crate::voice_gate::MAX_RELEASE_MS);
        self.bitrate_kbps = self.bitrate_kbps.clamp(16, 128);
        if !matches!(self.packet_ms, 5 | 10 | 20) {
            self.packet_ms = defaults.packet_ms;
        }
        self.jitter_ms = self.jitter_ms.clamp(5, 120).div_ceil(5) * 5;
        self.echo_delay_ms = self.echo_delay_ms.min(250);
        self.push_to_talk_release_ms = self
            .push_to_talk_release_ms
            .min(crate::voice_gate::MAX_PTT_RELEASE_MS);
        self.voice_chain = self.voice_chain.normalized();
        if !self.noise_model.is_built_in() {
            self.removed_noise_model = Some(self.noise_model);
            self.noise_model = NoiseModel::Enhanced;
        }
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct AudioDevices {
    pub labels: std::collections::BTreeMap<String, String>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub bluetooth: std::collections::HashSet<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
}

pub(crate) fn bluetooth_enumerator(name: &str) -> bool {
    matches!(
        name.to_ascii_uppercase().as_str(),
        "BTHENUM" | "BTHLEDEVICE"
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCue {
    Ring,
    Ringback,
    Mute,
    Unmute,
    Deafen,
    Undeafen,
    Join,
    Leave,
    CallEnd,
    Message,
    Moved,
    StreamStarted,
    StreamStopped,
    ViewerJoin,
    ViewerLeave,
}

impl AudioCue {
    pub const ALL: [Self; 15] = [
        Self::Message, Self::Ring, Self::Ringback, Self::Join, Self::Leave,
        Self::Moved, Self::CallEnd, Self::Mute, Self::Unmute, Self::Deafen, Self::Undeafen,
        Self::StreamStarted, Self::StreamStopped, Self::ViewerJoin, Self::ViewerLeave,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Message => "Message notification",
            Self::Ring => "Incoming call",
            Self::Ringback => "Outgoing call",
            Self::Join => "Joining voice",
            Self::Leave => "Leaving voice",
            Self::CallEnd => "Voice disconnected",
            Self::Mute => "Microphone muted",
            Self::Unmute => "Microphone unmuted",
            Self::Deafen => "Deafen on",
            Self::Undeafen => "Deafen off",
            Self::Moved => "Changing voice channel",
            Self::StreamStarted => "Screen share started",
            Self::StreamStopped => "Screen share stopped",
            Self::ViewerJoin => "Watching a screen share",
            Self::ViewerLeave => "No longer watching a screen share",
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn older_profiles_get_enhanced_noise_suppression_and_can_choose_rnnoise() {
        let old: super::AudioSettings = serde_json::from_str(r#"{"noise_suppression":true}"#).unwrap();
        assert_eq!(old.noise_model, super::NoiseModel::Enhanced);
        use crate::click_suppression::NoiseStrength;
        assert_eq!(old.noise_strength, NoiseStrength::High);
        assert_eq!(super::AudioSettings::new_profile().noise_strength, NoiseStrength::High);
        for strength in [NoiseStrength::Low, NoiseStrength::Normal, NoiseStrength::High] {
            let saved = serde_json::json!({"noise_model":"enhanced","noise_strength":strength});
            let loaded: super::AudioSettings = serde_json::from_value(saved).unwrap();
            assert_eq!(loaded.normalized().noise_strength, strength);
        }
        let chosen: super::AudioSettings = serde_json::from_str(r#"{"noise_model":"standard","noise_strength":"high"}"#).unwrap();
        assert_eq!((chosen.noise_model, chosen.noise_strength), (super::NoiseModel::Standard, crate::click_suppression::NoiseStrength::High));
        let text = serde_json::to_string(&chosen).unwrap();
        assert!(text.contains(r#""noise_model":"standard""#) && text.contains(r#""noise_strength":"high""#));
    }

    #[test]
    fn a_saved_model_this_build_lacks_loads_as_enhanced_with_a_note() {
        use super::{AudioSettings, NoiseModel};
        for model in [NoiseModel::DeepFilter3, NoiseModel::DeepFilter3LowLatency, NoiseModel::Gtcrn] {
            let text = format!(r#"{{"noise_model":{}}}"#, serde_json::to_string(&model).unwrap());
            let saved: AudioSettings = serde_json::from_str(&text).unwrap();
            assert_eq!(saved.noise_model, model, "{text} still parses");
            let loaded = saved.normalized();
            if cfg!(feature = "model-lab") {
                assert_eq!((loaded.noise_model, loaded.removed_noise_model), (model, None));
            } else {
                assert_eq!((loaded.noise_model, loaded.removed_noise_model), (NoiseModel::Enhanced, Some(model)));
                let written = serde_json::to_string(&loaded).unwrap();
                assert!(written.contains(r#""noise_model":"enhanced""#) && !written.contains("removed"), "{written}");
            }
        }
        for model in NoiseModel::ALL.into_iter().filter(|model| model.is_built_in()) {
            let loaded = AudioSettings { noise_model: model, ..Default::default() }.normalized();
            assert_eq!((loaded.noise_model, loaded.removed_noise_model), (model, None), "{model:?}");
        }
        assert!(NoiseModel::RnNoiseNew.is_built_in() && NoiseModel::DpdfNet8.is_built_in());
    }

    #[test]
    fn studio_is_a_third_noise_model_and_older_files_still_load() {
        use super::{AudioSettings, NoiseModel};
        // Files written before Studio existed: every value they can hold.
        for (text, model) in [
            (r#"{}"#, NoiseModel::Enhanced),
            (r#"{"noise_suppression":true}"#, NoiseModel::Enhanced),
            (r#"{"noise_model":"enhanced","noise_strength":"low"}"#, NoiseModel::Enhanced),
            (r#"{"noise_model":"standard"}"#, NoiseModel::Standard),
        ] {
            let old: AudioSettings = serde_json::from_str(text).unwrap();
            assert_eq!(old.noise_model, model, "{text}");
        }
        assert_eq!(AudioSettings::default().noise_model, NoiseModel::Enhanced);
        let studio: AudioSettings = serde_json::from_str(r#"{"noise_model":"studio"}"#).unwrap();
        assert_eq!(studio.noise_model, NoiseModel::Studio);
        assert!(serde_json::to_string(&studio).unwrap().contains(r#""noise_model":"studio""#));
        for model in [NoiseModel::Enhanced, NoiseModel::Standard, NoiseModel::Studio] {
            assert_eq!(NoiseModel::from_u32(model as u32), model);
        }
        // Studio: 40 ms of look-ahead and 10 ms of hand-off to its thread on
        // top of the 10 ms the others have.
        let budget = |model| {
            AudioSettings { noise_model: model, ..Default::default() }
                .voice_delay_budget()
                .suppression_ms
        };
        assert_eq!(
            (budget(NoiseModel::Enhanced), budget(NoiseModel::Standard), budget(NoiseModel::Studio)),
            (10, 10, 60)
        );
    }

    #[test]
    fn gate_ramps_are_bounded_and_older_profiles_get_soft_defaults() {
        let old: super::AudioSettings = serde_json::from_str(r#"{"activation_hold_ms":300}"#).unwrap();
        assert_eq!((old.activation_attack_ms, old.activation_hold_ms, old.activation_release_ms), (5, 300, 80));
        let wild = super::AudioSettings {
            activation_attack_ms: u32::MAX,
            activation_release_ms: u32::MAX,
            ..Default::default()
        }
        .normalized();
        assert_eq!((wild.activation_attack_ms, wild.activation_release_ms), (50, 500));
    }

    #[test]
    fn push_to_talk_release_delay_defaults_to_200_ms_for_older_files_and_is_bounded() {
        // A file saved before the setting existed.
        let old: super::AudioSettings =
            serde_json::from_str(r#"{"transmission":"push_to_talk","activation_hold_ms":300}"#).unwrap();
        assert_eq!(old.push_to_talk_release_ms, 200);
        assert_eq!(super::AudioSettings::default().push_to_talk_release_ms, 200);
        let saved = super::AudioSettings { push_to_talk_release_ms: 750, ..Default::default() };
        let loaded: super::AudioSettings = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(loaded.push_to_talk_release_ms, 750);
        let wild = super::AudioSettings { push_to_talk_release_ms: u32::MAX, ..Default::default() }.normalized();
        assert_eq!(wild.push_to_talk_release_ms, 2000);
        let off = super::AudioSettings { push_to_talk_release_ms: 0, ..Default::default() }.normalized();
        assert_eq!(off.push_to_talk_release_ms, 0);
    }

    #[test]
    fn zero_volume_recovery_preserves_call_policy_and_unsaved_device_choices() {
        let applied = super::AudioSettings {
            input_device: Some("call microphone".into()),
            output_device: Some("call headset".into()),
            microphone_gain: 0.0,
            playback_volume: 0.0,
            transmission: super::TransmissionMode::PushToTalk,
            automatic_sensitivity: Some(false),
            activation_threshold: 0.03,
            ..Default::default()
        };
        let mut edited = applied.clone();
        edited.input_device = Some("pending microphone".into());
        edited.activation_threshold = 0.05;
        assert_eq!(super::LocalVolumeIssue::current(&applied, false, true), None);
        let issue = super::LocalVolumeIssue::current(&applied, true, false).unwrap();
        assert_eq!(issue, super::LocalVolumeIssue::Output);
        let restored = super::quick_audio_change(&applied, &mut edited, |audio| issue.restore(audio));
        let mut expected = applied.clone();
        expected.playback_volume = super::AudioSettings::default().playback_volume;
        assert_eq!(restored, expected);
        assert_eq!(edited.input_device.as_deref(), Some("pending microphone"));
        assert_eq!(edited.activation_threshold, 0.05);
        assert_eq!(edited.playback_volume, restored.playback_volume);
        // A deliberately muted microphone needs no volume recovery suggestion.
        assert_eq!(super::LocalVolumeIssue::current(&restored, true, false), None);
        let issue = super::LocalVolumeIssue::current(&restored, false, false).unwrap();
        assert_eq!(issue, super::LocalVolumeIssue::Microphone);
        let restored = super::quick_audio_change(&restored, &mut edited, |audio| issue.restore(audio));
        expected.microphone_gain = super::AudioSettings::new_profile().microphone_gain;
        assert_eq!(restored, expected);
        assert_eq!(super::LocalVolumeIssue::current(&restored, false, false), None);
        assert_eq!(edited.input_device.as_deref(), Some("pending microphone"));
        assert_eq!(edited.activation_threshold, 0.05);
    }

    #[test]
    fn bluetooth_names_and_measured_playback_reserves_are_conservative() {
        for name in ["BTHENUM", "BTHLEDevice"] {
            assert!(super::bluetooth_enumerator(name));
        }
        for name in ["USB", "", "USB BTHENUM"] {
            assert!(!super::bluetooth_enumerator(name));
        }
        let settings = super::AudioSettings::default();
        assert_eq!(
            settings
                .voice_delay_budget_for_output(Some(2.5))
                .playback_ms,
            2.5 + super::super::voice_output::FILTER_DELAY_MS
        );
        assert_eq!(
            settings.voice_delay_budget_for_output(None).playback_ms,
            5.0 + super::super::voice_output::FILTER_DELAY_MS
        );
    }

    #[test]
    fn new_profiles_start_with_the_maintainers_tuned_voice_settings() {
        use crate::voice_chain::VoiceChainPreset;
        let new = super::AudioSettings::new_profile();
        assert_eq!(new.microphone_gain, 1.3);
        assert_eq!(new.bitrate_kbps, 128);
        assert_eq!(new.packet_samples(), 480);
        assert!(new.automatic_packets);
        assert!(new.adaptive_jitter);
        assert_eq!(new.latency_mode(), super::LatencyMode::Adaptive);
        assert_eq!(new.jitter_ms, 10);
        let budget = new.voice_delay_budget();
        assert_eq!((budget.receive_min_ms, budget.receive_max_ms), (5, 80));
        assert!(new.echo_cancellation);
        assert!(new.automatic_sensitivity());
        assert_eq!(new.input_device, None);
        assert_eq!(new.output_device, None);
        let chain = new.voice_chain;
        assert_eq!(chain.preset, VoiceChainPreset::Custom);
        assert!(chain.high_pass && chain.expander && chain.de_esser && chain.compressor && chain.limiter);
        assert!(!chain.eq);
        let natural = VoiceChainPreset::Natural.settings().unwrap();
        assert_eq!(
            crate::voice_chain::VoiceChainSettings {
                preset: VoiceChainPreset::Natural,
                expander: false,
                de_esser: false,
                ..chain
            },
            natural
        );
        // Bounds do not change the new values.
        assert_eq!(new.clone().normalized(), new);
        let mut reset = super::AudioSettings { microphone_gain: 3.0, ..Default::default() };
        reset.reset_to_new_profile();
        assert_eq!(reset, new);
    }

    #[test]
    fn saved_profiles_keep_every_voice_value_they_stored() {
        // A profile saved by 2.0.0 with that version's values reads back unchanged.
        let old = super::AudioSettings::default();
        let text = serde_json::to_string(&old).unwrap();
        let back: super::AudioSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, old);
        assert_eq!(back.microphone_gain, 1.5);
        assert_eq!(back.bitrate_kbps, 96);
        assert_eq!(back.packet_samples(), 480);
        assert!(back.adaptive_jitter && !back.echo_cancellation);
    }

    #[test]
    fn new_profiles_start_natural_and_saved_profiles_keep_their_sound() {
        use crate::voice_chain::VoiceChainPreset;
        assert!(super::AudioSettings::new_profile().voice_chain.active());
        assert_eq!(super::AudioSettings::default().voice_chain.preset, VoiceChainPreset::Off);
        // A profile saved before the voice chain existed has no field for it.
        let saved: super::AudioSettings = serde_json::from_str(r#"{"microphone_gain":1.0}"#).unwrap();
        assert_eq!(saved.voice_chain.preset, VoiceChainPreset::Off);
        assert!(!saved.voice_chain.active());
    }
    #[test]
    fn older_manual_sensitivity_is_kept_and_factory_sensitivity_becomes_automatic() {
        let factory: super::AudioSettings =
            serde_json::from_str(r#"{"activation_threshold":0.02,"microphone_gain":1.0}"#).unwrap();
        assert!(factory.automatic_sensitivity());
        assert_eq!(factory.microphone_gain, 1.0);
        assert!(factory.automatic_microphone_volume);
        let manual: super::AudioSettings =
            serde_json::from_str(r#"{"activation_threshold":0.013}"#).unwrap();
        assert!(!manual.automatic_sensitivity());
        let explicit: super::AudioSettings = serde_json::from_str(r#"{"activation_threshold":0.02,"automatic_sensitivity":false,"automatic_microphone_volume":false}"#).unwrap();
        assert!(!explicit.automatic_sensitivity());
        assert!(!explicit.automatic_microphone_volume);
        assert!(super::AudioSettings::default().voice_qos);
        assert!(factory.voice_qos);
        assert_eq!(super::AudioSettings::default().packet_ms, 10);
        assert_eq!(super::AudioSettings::default().jitter_ms, 10);
    }
    use super::*;

    #[test]
    fn voice_delay_budget_models_batching_without_double_counting_and_adaptive_range() {
        // Fractional FIR delay introduces ordinary f32 rounding in differences.
        let assert_ms = |actual: f32, expected: f32| {
            assert!(
                (actual - expected).abs() < 0.00001,
                "{actual} != {expected}"
            );
        };
        let mut settings = AudioSettings {
            packet_ms: 5,
            noise_suppression: false,
            ..Default::default()
        };
        let dry = settings.voice_delay_budget();
        assert_eq!(dry.capture_ms, 5.0);
        assert_eq!(dry.suppression_ms, 0);
        assert_eq!(dry.playback_ms, 5.0 + 32.0 / 48.0);
        let mut encoder =
            opus::Encoder::new(48_000, opus::Channels::Mono, opus::Application::LowDelay).unwrap();
        assert_eq!(
            dry.codec_ms.unwrap(),
            encoder.get_lookahead().unwrap() as f32 / 48.0
        );
        settings.noise_suppression = true;
        let denoised = settings.voice_delay_budget();
        assert_ms(
            denoised.total_ms().unwrap().0 - dry.total_ms().unwrap().0,
            15.0,
        );
        settings.packet_ms = 10;
        assert_eq!(settings.voice_delay_budget(), denoised);
        settings.packet_ms = 20;
        assert_ms(
            settings.voice_delay_budget().total_ms().unwrap().0 - denoised.total_ms().unwrap().0,
            20.0,
        );
        settings.set_latency_mode(LatencyMode::Adaptive);
        let automatic = settings.voice_delay_budget();
        let (low, high) = automatic.total_ms().unwrap();
        assert_ms(high - low, 75.0);
        assert!(automatic.label().contains('–'));
        settings.set_latency_mode(LatencyMode::Balanced);
        assert_ms(
            settings.voice_delay_budget().total_ms().unwrap().0 - low,
            35.0,
        );
    }

    #[test]
    fn trigger_reference_and_volume_settings_do_not_invent_fixed_delay() {
        let base = AudioSettings::default();
        let varied = AudioSettings {
            activation_hold_ms: 1000,
            activation_threshold: 0.5,
            transmission: TransmissionMode::VoiceActivation,
            echo_delay_ms: 250,
            bitrate_kbps: 128,
            microphone_gain: 4.0,
            playback_volume: 2.0,
            tcp_fallback_enabled: true,
            overlay_enabled: true,
            whisper_enabled: true,
            ducking_enabled: true,
            priority_enabled: true,
            input_device: Some("Different device".into()),
            ..base.clone()
        };
        assert_eq!(base.voice_delay_budget(), varied.voice_delay_budget());
        let invalid = AudioSettings {
            packet_ms: u32::MAX,
            jitter_ms: u32::MAX,
            adaptive_jitter: false,
            ..base
        };
        let bounded = invalid.voice_delay_budget();
        assert_eq!(bounded.capture_ms, 10.0);
        assert_eq!(bounded.receive_max_ms, 120);
    }

    #[test]
    fn recovery_is_optional_keeps_ten_ms_and_reports_its_actual_codec_delay() {
        let mut settings = AudioSettings::default();
        assert!(!settings.loss_recovery_enabled());
        let ordinary = settings.voice_delay_budget();
        settings.recover_packet_loss = true;
        assert!(settings.loss_recovery_enabled());
        assert_eq!((settings.packet_ms, settings.jitter_ms), (10, 10));
        let robust = settings.voice_delay_budget();
        let mut encoder = make_voice_encoder_with_recovery(96, true).unwrap();
        assert!(encoder.get_inband_fec().unwrap());
        assert_eq!(encoder.get_packet_loss_perc().unwrap(), 10);
        assert_eq!(
            robust.codec_ms,
            Some(encoder.get_lookahead().unwrap() as f32 / 48.0)
        );
        assert!(robust.codec_ms.unwrap() >= ordinary.codec_ms.unwrap());
        encoder.reset_state().unwrap();
        assert!(encoder.get_inband_fec().unwrap());
        settings.set_packet_samples(120);
        assert!(!settings.loss_recovery_enabled());
        assert_eq!(settings.voice_delay_budget().codec_ms, ordinary.codec_ms);
        settings.set_packet_samples(960);
        assert!(settings.loss_recovery_enabled());
        let saved = serde_json::to_string(&settings).unwrap();
        assert!(
            serde_json::from_str::<AudioSettings>(&saved)
                .unwrap()
                .recover_packet_loss
        );
        assert!(
            !serde_json::from_str::<AudioSettings>("{}")
                .unwrap()
                .recover_packet_loss
        );
    }

    #[test]
    fn loss_recovery_defaults_to_automatic_and_keeps_a_saved_always_or_off() {
        assert_eq!(AudioSettings::default().loss_recovery(), LossRecovery::Automatic);
        let parse = |json: &str| serde_json::from_str::<AudioSettings>(json).unwrap();
        // Profiles from before the choice existed: on stays Always, the old
        // default (off) becomes Automatic.
        assert_eq!(parse("{}").loss_recovery(), LossRecovery::Automatic);
        assert_eq!(parse(r#"{"recover_packet_loss":false}"#).loss_recovery(), LossRecovery::Automatic);
        assert_eq!(parse(r#"{"recover_packet_loss":true}"#).loss_recovery(), LossRecovery::Always);
        for choice in [LossRecovery::Off, LossRecovery::Automatic, LossRecovery::Always] {
            let mut settings = AudioSettings::default();
            settings.set_loss_recovery(choice);
            let saved = serde_json::to_string(&settings).unwrap();
            assert_eq!(parse(&saved).loss_recovery(), choice);
            // Only Always starts a call with recovery; Automatic waits for measured loss.
            assert_eq!(settings.loss_recovery_enabled(), choice == LossRecovery::Always);
        }
        // Measured loss switches Automatic only, and never below 10 ms packets.
        assert!(LossRecovery::Automatic.active(true, 480));
        assert!(!LossRecovery::Automatic.active(false, 480));
        assert!(!LossRecovery::Automatic.active(true, 240));
        assert!(!LossRecovery::Off.active(true, 960));
        assert!(LossRecovery::Always.active(false, 960));
        assert!(!LossRecovery::Always.active(false, 120));
        // Short packets: copies instead of FEC, on any measured loss.
        for samples in [120, 240] {
            assert!(!LossRecovery::Automatic.copies(false, false, samples));
            assert!(LossRecovery::Automatic.copies(true, false, samples));
            assert!(LossRecovery::Automatic.copies(false, true, samples));
            assert!(LossRecovery::Always.copies(false, false, samples));
            assert!(!LossRecovery::Off.copies(true, true, samples));
        }
        // 10 and 20 ms: copies only for loss runs, FEC for the rest.
        for samples in [480, 960] {
            assert!(!LossRecovery::Automatic.copies(true, false, samples));
            assert!(LossRecovery::Automatic.copies(false, true, samples));
            assert!(LossRecovery::Always.copies(true, true, samples));
            assert!(!LossRecovery::Always.copies(true, false, samples));
            assert!(!LossRecovery::Off.copies(true, true, samples));
        }
    }

    #[test]
    fn speech_start_budget_is_explicit_optional_and_never_applies_to_push_to_talk() {
        let mut settings = AudioSettings::default();
        let with = settings.voice_delay_budget();
        assert_eq!(with.speech_start_ms, 10.0);
        assert_eq!((settings.packet_ms, settings.jitter_ms), (10, 10));
        settings.preserve_speech_start = false;
        assert_eq!(settings.voice_delay_budget().speech_start_ms, 0.0);
        assert!(
            (with.total_ms().unwrap().0
                - settings.voice_delay_budget().total_ms().unwrap().0
                - 10.0)
                .abs()
                < 0.00001
        );
        settings.preserve_speech_start = true;
        settings.packet_ms = 20;
        assert_eq!(settings.voice_delay_budget().speech_start_ms, 20.0);
        settings.transmission = TransmissionMode::PushToTalk;
        assert_eq!(settings.voice_delay_budget().speech_start_ms, 0.0);
        settings.transmission = TransmissionMode::Continuous;
        assert_eq!(settings.voice_delay_budget().speech_start_ms, 0.0);
        let old: AudioSettings = serde_json::from_str("{}").unwrap();
        assert!(old.preserve_speech_start);
        let explicit: AudioSettings =
            serde_json::from_str(r#"{"preserve_speech_start":false}"#).unwrap();
        assert!(!explicit.preserve_speech_start);
    }

    #[test]
    fn gaming_features_default_off_round_trip_independently_and_normalize_levels() {
        let defaults = AudioSettings::default();
        assert_eq!(defaults.packet_ms, 10);
        assert!(
            !defaults.overlay_enabled
                && !defaults.ducking_enabled
                && !defaults.priority_enabled
                && !defaults.whisper_enabled
        );
        for field in [
            "overlay_enabled",
            "ducking_enabled",
            "priority_enabled",
            "whisper_enabled",
        ] {
            let value = serde_json::json!({field: true});
            let settings: AudioSettings = serde_json::from_value(value).unwrap();
            let restored: AudioSettings =
                serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(settings, restored);
            let enabled: Vec<_> = [
                settings.overlay_enabled,
                settings.ducking_enabled,
                settings.priority_enabled,
                settings.whisper_enabled,
            ]
            .into_iter()
            .filter(|enabled| *enabled)
            .collect();
            assert_eq!(enabled.len(), 1);
        }
        let settings = AudioSettings {
            ducking_volume: f32::NAN,
            priority_volume: 4.0,
            overlay_x: -2.0,
            overlay_y: f32::INFINITY,
            ..Default::default()
        }
        .normalized();
        assert_eq!(settings.ducking_volume, defaults.ducking_volume);
        assert_eq!(settings.priority_volume, 1.0);
        assert_eq!(settings.overlay_x, 0.0);
        assert_eq!(settings.overlay_y, defaults.overlay_y);
    }
    #[test]
    fn resetting_voice_settings_gives_what_a_new_profile_starts_with() {
        use crate::voice_chain::VoiceChainPreset;
        let mut changed = AudioSettings {
            microphone_gain: 3.0,
            packet_ms: 20,
            tcp_fallback_enabled: false,
            input_device: Some("Other microphone".into()),
            ..Default::default()
        };
        changed.voice_chain.apply_preset(VoiceChainPreset::Gaming);
        changed.reset_to_new_profile();
        assert_eq!(changed, AudioSettings::new_profile());
        assert!(changed.voice_chain.active());
    }
    #[test]
    fn tcp_voice_fallback_is_on_by_default_and_a_saved_choice_is_kept() {
        assert!(AudioSettings::default().tcp_fallback_enabled);
        assert!(AudioSettings::new_profile().tcp_fallback_enabled);
        // A file written before the setting existed gets the default.
        let old: AudioSettings = serde_json::from_str(r#"{"noise_suppression":true}"#).unwrap();
        assert!(old.tcp_fallback_enabled);
        // Someone who saved it off keeps it off.
        let off = AudioSettings { tcp_fallback_enabled: false, ..Default::default() };
        let text = serde_json::to_string(&off).unwrap();
        let back: AudioSettings = serde_json::from_str(&text).unwrap();
        assert!(!back.tcp_fallback_enabled);
        assert_eq!(back, off);
    }
    #[test]
    fn packet_duration_preferences_round_trip_and_preserve_explicit_choices() {
        assert_eq!(
            serde_json::from_str::<AudioSettings>("{}")
                .unwrap()
                .packet_ms,
            10
        );
        for duration in [5, 10, 20] {
            let settings = AudioSettings {
                packet_ms: duration,
                jitter_ms: duration,
                ..Default::default()
            }
            .normalized();
            let restored: AudioSettings =
                serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(restored.packet_ms, duration);
            assert_eq!(restored.jitter_ms, duration);
        }
        for duration in [0, 6, 15, u32::MAX] {
            assert_eq!(
                AudioSettings {
                    packet_ms: duration,
                    ..Default::default()
                }
                .normalized()
                .packet_ms,
                10
            );
        }
    }

    #[test]
    fn old_preferences_have_defaults_and_invalid_dsp_values_are_bounded() {
        let old: AudioSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(
            old,
            AudioSettings {
                adaptive_jitter: false,
                ..Default::default()
            }
        );
        let invalid = AudioSettings {
            microphone_gain: f32::NAN,
            playback_volume: f32::INFINITY,
            activation_threshold: -1.0,
            jitter_ms: 21,
            bitrate_kbps: u32::MAX,
            activation_hold_ms: u32::MAX,
            ..Default::default()
        }
        .normalized();
        assert_eq!(
            invalid.microphone_gain,
            AudioSettings::default().microphone_gain
        );
        assert_eq!(invalid.playback_volume, 1.0);
        assert_eq!(invalid.activation_threshold, 0.001);
        assert_eq!(invalid.jitter_ms, 25);
        assert_eq!(invalid.bitrate_kbps, 128);
        assert_eq!(invalid.activation_hold_ms, 1000);
    }

    #[test]
    fn only_the_whole_first_timing_is_replaced() {
        let new = AudioSettings::new_profile();
        // What Relay 2.0.1 to 2.0.7 saved for a new profile.
        let mut first = AudioSettings { automatic_packets: false, microphone_gain: 2.0, ..new.clone() };
        first.set_packet_samples(120);
        first.set_latency_mode(LatencyMode::LowLatency);
        let mut moved = first.clone();
        assert!(moved.leave_first_timing());
        assert_eq!(moved, AudioSettings { microphone_gain: 2.0, ..new.clone() });
        assert!(!moved.leave_first_timing());
        // One value of it chosen by the person: all of it is theirs.
        let changes: [fn(&mut AudioSettings); 5] = [
            |s| s.set_latency_mode(LatencyMode::Balanced),
            |s| s.set_latency_mode(LatencyMode::Adaptive),
            |s| s.set_packet_samples(480),
            |s| s.bitrate_kbps = 96,
            |s| s.automatic_packets = true,
        ];
        for change in changes {
            let mut chosen = first.clone();
            change(&mut chosen);
            let before = chosen.clone();
            assert!(!chosen.leave_first_timing());
            assert_eq!(chosen, before);
        }
        // "Low latency" chosen in a profile of any other version.
        for mut other in [AudioSettings::default(), new] {
            other.set_latency_mode(LatencyMode::LowLatency);
            assert!(!other.leave_first_timing());
        }
    }

    #[test]
    fn new_preferences_use_one_frame_but_explicit_old_receive_buffers_survive() {
        let factory = AudioSettings::default();
        assert_eq!(factory.latency_mode(), LatencyMode::Adaptive);
        let explicit: AudioSettings =
            serde_json::from_str(r#"{"adaptive_jitter":false,"jitter_ms":10}"#).unwrap();
        assert_eq!(explicit.latency_mode(), LatencyMode::LowLatency);
        let fresh: AudioSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(fresh.jitter_ms, 10);
        assert_eq!(fresh.latency_mode(), LatencyMode::LowLatency);
        for value in [20, 40, 60, 120] {
            let saved: AudioSettings =
                serde_json::from_str(&format!("{{\"jitter_ms\":{value}}}")).unwrap();
            let restored: AudioSettings =
                serde_json::from_str(&serde_json::to_string(&saved.normalized()).unwrap()).unwrap();
            assert_eq!(restored.jitter_ms, value);
            assert!(!restored.adaptive_jitter);
        }
    }

    #[test]
    fn receive_buffer_presets_only_change_the_buffer_and_custom_values_stay_bounded() {
        let mut audio = AudioSettings {
            input_device: Some("Chosen input".into()),
            output_device: Some("Chosen output".into()),
            transmission: TransmissionMode::PushToTalk,
            microphone_gain: 1.5,
            playback_volume: 0.7,
            jitter_ms: 80,
            adaptive_jitter: false,
            ..Default::default()
        };
        let original = audio.clone();
        assert_eq!(audio.latency_mode(), LatencyMode::Custom);
        audio.set_latency_mode(LatencyMode::Custom);
        assert_eq!(audio, original);
        for (mode, expected) in [(LatencyMode::Balanced, 40), (LatencyMode::LowLatency, 10)] {
            audio.set_latency_mode(mode);
            let mut expected_audio = original.clone();
            expected_audio.jitter_ms = expected;
            assert_eq!(audio, expected_audio);
            assert_eq!(audio.latency_mode(), mode);
        }
        for (input, expected) in [(0, 5), (6, 10), (21, 25), (u32::MAX, 120)] {
            audio.jitter_ms = input;
            audio.set_latency_mode(LatencyMode::Custom);
            assert_eq!(audio.jitter_ms, expected);
        }
    }

    #[test]
    fn adaptive_choice_round_trips_and_manual_presets_disable_it() {
        let mut audio = AudioSettings::default();
        audio.set_latency_mode(LatencyMode::Adaptive);
        assert_eq!(audio.latency_mode(), LatencyMode::Adaptive);
        let restored: AudioSettings =
            serde_json::from_str(&serde_json::to_string(&audio).unwrap()).unwrap();
        assert_eq!(restored, audio);
        for mode in [
            LatencyMode::LowLatency,
            LatencyMode::Balanced,
            LatencyMode::Custom,
        ] {
            audio.set_latency_mode(LatencyMode::Adaptive);
            audio.set_latency_mode(mode);
            assert!(!audio.adaptive_jitter);
        }
    }
    #[test]
    fn fractional_packets_preserve_existing_profiles_and_dsp_batch_floor() {
        let mut settings = AudioSettings {
            noise_suppression: false,
            echo_cancellation: false,
            ..Default::default()
        };
        settings.set_packet_samples(120);
        assert_eq!(settings.packet_duration_ms(), 2.5);
        assert_eq!(settings.voice_delay_budget().capture_ms, 2.5);
        let restored: AudioSettings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.packet_samples(), 120);
        settings.noise_suppression = true;
        assert_eq!(settings.voice_delay_budget().capture_ms, 10.0);
        settings.set_packet_samples(480);
        assert!(!settings.ultra_short_packets);
        assert_eq!(settings.packet_duration_ms(), 10.0);
        let old: AudioSettings = serde_json::from_str("{\"packet_ms\":5}").unwrap();
        assert_eq!(old.packet_samples(), 240);
    }

    #[test]
    fn linked_low_delay_opus_reports_real_lookahead_for_every_packet_duration() {
        for bitrate in [32, 64, 128] {
            for samples in [120, 240, 480, 960] {
                let mut encoder = make_voice_encoder(bitrate).unwrap();
                let mut encoded = [0; 1500];
                encoder
                    .encode_float(&vec![0.1; samples], &mut encoded)
                    .unwrap();
                let lookahead = encoder.get_lookahead().unwrap();
                assert_eq!(
                    lookahead, 120,
                    "linked native low-delay Opus changed its lookahead"
                );
                assert_eq!(
                    AudioSettings::default().voice_delay_budget().codec_ms,
                    Some(lookahead as f32 / 48.0)
                );
                println!(
                    "Opus: {bitrate} kbps, {} ms packet, lookahead {lookahead} samples = {} ms",
                    samples as f32 / 48.0,
                    lookahead as f32 / 48.0
                );
            }
        }
    }

    #[test]
    fn hearing_settings_are_at_the_end_and_older_files_get_leveling_on_and_cleanup_off() {
        use super::AudioSettings;
        // Files written before these settings existed: leveling on, clean-up off.
        for text in [r#"{}"#, r#"{"playback_volume":0.6,"noise_model":"studio"}"#] {
            let old: AudioSettings = serde_json::from_str(text).unwrap();
            assert!(old.level_voices, "{text}");
            assert!(!old.clean_incoming, "{text}");
        }
        let defaults = AudioSettings::default();
        assert!(defaults.level_voices && !defaults.clean_incoming);
        // Both are saved, last, and read back.
        let chosen = AudioSettings { level_voices: false, clean_incoming: true, ..Default::default() };
        let text = serde_json::to_string(&chosen).unwrap();
        assert!(text.ends_with(r#""level_voices":false,"clean_incoming":true}"#), "{text}");
        let back: AudioSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, chosen);
        assert_eq!(back.clone().normalized(), back);
        // Leveling is a gain only; the clean-up adds 67.5 ms to what you hear.
        let budget = |settings: &AudioSettings| settings.voice_delay_budget();
        assert_eq!(budget(&defaults).incoming_cleanup_ms, 0.0);
        assert_eq!(
            budget(&AudioSettings { level_voices: false, ..Default::default() }),
            budget(&defaults)
        );
        let cleaned = AudioSettings { clean_incoming: true, ..Default::default() };
        assert_eq!(budget(&cleaned).incoming_cleanup_ms, 67.5);
        let (with, without) = (budget(&cleaned).total_ms().unwrap(), budget(&defaults).total_ms().unwrap());
        assert_eq!((with.0 - without.0, with.1 - without.1), (67.5, 67.5));
    }
}

#[cfg(test)]
mod model_comparison_tests {
    use super::*;
    #[test]
    fn model_catalog_preserves_saved_settings_and_accounts_for_worker_handoff() {
        assert_eq!(NoiseModel::RECOMMENDED, NoiseModel::default());
        assert_eq!(NoiseModel::Enhanced as u32, 0);
        assert_eq!(NoiseModel::Standard as u32, 1);
        assert_eq!(NoiseModel::Studio as u32, 2);
        for model in NoiseModel::ALL {
            assert_eq!(NoiseModel::from_u32(model as u32), model);
            let json = serde_json::to_string(&model).unwrap();
            assert_eq!(serde_json::from_str::<NoiseModel>(&json).unwrap(), model);
            let a = model.suppression_ms_for(480);
            let b = model.suppression_ms_for(960);
            assert_eq!(b - a, if model.comparison().is_some() { 10 } else { 0 });
        }
    }
}
