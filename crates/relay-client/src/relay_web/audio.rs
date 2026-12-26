//! Voice settings for the new UI (`audio.*` on the Relay-only channel).
//!
//! The egui settings page edits `prefs.audio` directly; the page in the
//! WebView sends changes instead. This module turns those changes into the
//! same `AudioSettings` the egui page writes, so both UIs save identical
//! profiles. Rules kept from the egui page:
//!
//! * Edits go to a draft that Listen to Myself plays live; "Save changes"
//!   applies the draft to calls.
//! * Every value is clamped by `AudioSettings::normalized`, exactly as when a
//!   profile is loaded.
//! * Choices that set several fields at once (loss recovery, receive latency,
//!   packet length, voice chain preset) go through the same setters the egui
//!   page uses, so the page never has to know how they map.
//! * Noise suppression and "keep the beginning of words" stay as saved; this
//!   module adds no new way to turn them off.

use crate::audio_settings::{
    AudioSettings, AutomaticVolumeModel, LatencyMode, LossRecovery, NoiseModel, TransmissionMode,
};
use crate::click_suppression::NoiseStrength;
use crate::self_listen::{db, METER_FLOOR_DB};
use crate::voice_chain::{ChainMeters, VoiceChainPreset};
use crate::voice_gate::GateReading;
use relay_fluxer_bridge::relay_host::{merge, ApiError};
use serde_json::{json, Value};

/// Fields the page may not write: the "removed model" notice is derived when
/// a profile loads and is never saved.
const READ_ONLY: &[&str] = &["removed_noise_model"];

/// The saved settings and the draft the settings page is editing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AudioDraft {
    pub saved: AudioSettings,
    pub draft: AudioSettings,
}

impl AudioDraft {
    pub(crate) fn new(saved: AudioSettings) -> Self {
        Self { draft: saved.clone(), saved }
    }

    pub(crate) fn dirty(&self) -> bool {
        self.saved != self.draft
    }

    /// What `audio.settings.get` and every change answer with.
    /// `output_period_ms` is the measured Windows output period, when a call
    /// or Listen to Myself is running.
    pub(crate) fn snapshot(&self, output_period_ms: Option<f32>) -> Value {
        json!({
            "saved": to_json(&self.saved),
            "draft": to_json(&self.draft),
            "dirty": self.dirty(),
            "choices": choices(&self.draft),
            "delay": delay(&self.draft, output_period_ms),
        })
    }

    /// `audio.settings.patch`: `{"settings": {...}, "choices": {...}}`, both
    /// optional. Nothing changes when any part is refused.
    pub(crate) fn patch(&mut self, params: &Value) -> Result<(), ApiError> {
        let mut next = self.draft.clone();
        if let Some(settings) = params.get("settings") {
            let mut value = serde_json::to_value(&next).map_err(internal)?;
            merge::apply(&mut value, settings, READ_ONLY)?;
            next = serde_json::from_value(value)
                .map_err(|error| ApiError::bad_request(format!("A setting has a value Relay cannot use: {error}")))?;
        }
        if let Some(choices) = params.get("choices") {
            apply_choices(&mut next, choices)?;
        }
        for key in params.as_object().into_iter().flat_map(|map| map.keys()) {
            if key != "settings" && key != "choices" {
                return Err(ApiError::field(key.as_str(), "Send settings or choices."));
            }
        }
        self.draft = next.normalized();
        Ok(())
    }

    /// `audio.quick.patch`: the same change to the saved profile and to the
    /// draft, so a menu saves neither the draft's other edits nor loses its
    /// own change to the next "Save changes". Returns what must be applied.
    pub(crate) fn patch_saved(&mut self, params: &Value) -> Result<AudioSettings, ApiError> {
        let mut saved = Self::new(self.saved.clone());
        saved.patch(params)?;
        self.patch(params)?;
        self.saved = saved.draft;
        Ok(self.saved.clone())
    }

    /// `audio.settings.save`: the draft becomes the saved profile. Returns the
    /// settings the caller must store and apply to a running call.
    pub(crate) fn save(&mut self) -> AudioSettings {
        self.saved = self.draft.clone();
        self.saved.clone()
    }

    pub(crate) fn discard(&mut self) {
        self.draft = self.saved.clone();
    }

    /// `audio.settings.reset`, as "Reset voice and video settings" on the
    /// egui Troubleshooting page: everything back to what a new profile starts
    /// with, in the draft.
    pub(crate) fn reset(&mut self) {
        self.draft = AudioSettings::new_profile();
    }

    /// `audio.chain.preset`.
    pub(crate) fn chain_preset(&mut self, params: &Value) -> Result<(), ApiError> {
        let name = params
            .get("preset")
            .and_then(Value::as_str)
            .ok_or_else(|| ApiError::field("preset", "Choose a preset."))?;
        let preset = chain_preset_from(name)?;
        self.draft.voice_chain.apply_preset(preset);
        Ok(())
    }
}

fn internal(error: serde_json::Error) -> ApiError {
    ApiError::failed(format!("Relay could not read its voice settings: {error}"))
}

fn to_json(settings: &AudioSettings) -> Value {
    serde_json::to_value(settings).unwrap_or(Value::Null)
}

/// The derived choices the page shows as single controls.
fn choices(settings: &AudioSettings) -> Value {
    json!({
        "loss_recovery": loss_recovery_name(settings.loss_recovery()),
        "latency_mode": latency_name(settings.latency_mode()),
        "packet_samples": settings.packet_samples(),
        "automatic_packets": settings.automatic_packets,
        "block_ms": settings.voice_delay_budget().capture_ms,
        "filter_ms": settings.voice_delay_budget().suppression_ms,
        "automatic_sensitivity": settings.automatic_sensitivity(),
        "chain_preset": chain_preset_name(settings.voice_chain.preset),
        "noise": if settings.noise_suppression { noise_model_name(settings.noise_model) } else { "none" },
    })
}

fn apply_choices(settings: &mut AudioSettings, choices: &Value) -> Result<(), ApiError> {
    let Value::Object(map) = choices else {
        return Err(ApiError::field("choices", "Choices must be an object."));
    };
    for (key, value) in map {
        let field = format!("choices.{key}");
        let text = || value.as_str().ok_or_else(|| ApiError::field(field.clone(), "Expected a name."));
        match key.as_str() {
            "loss_recovery" => settings.set_loss_recovery(match text()? {
                "automatic" => LossRecovery::Automatic,
                "always" => LossRecovery::Always,
                "off" => LossRecovery::Off,
                _ => return Err(ApiError::field(field, "Unknown loss recovery choice.")),
            }),
            "latency_mode" => settings.set_latency_mode(match text()? {
                "automatic" => LatencyMode::Adaptive,
                "low_latency" => LatencyMode::LowLatency,
                "balanced" => LatencyMode::Balanced,
                "custom" => LatencyMode::Custom,
                _ => return Err(ApiError::field(field, "Unknown receive latency choice.")),
            }),
            "packet_samples" => {
                if value.as_u64() == Some(0) {
                    settings.automatic_packets = true;
                    continue;
                }
                let samples = value.as_u64().unwrap_or(u64::MAX) as usize;
                if !matches!(samples, 120 | 240 | 480 | 960) {
                    return Err(ApiError::field(field, "Choose 2.5, 5, 10 or 20 ms."));
                }
                settings.set_packet_samples(samples);
            }
            "automatic_sensitivity" => {
                settings.automatic_sensitivity =
                    Some(value.as_bool().ok_or_else(|| ApiError::field(field.clone(), "Expected true or false."))?);
            }
            "headset_natural" if value.as_bool() == Some(true) => {
                settings.voice_chain.apply_preset(VoiceChainPreset::Natural);
                settings.voice_chain.expander = true;
                settings.voice_chain = settings.voice_chain.normalized();
                settings.noise_suppression = false;
                settings.echo_cancellation = false;
                settings.automatic_volume_model = AutomaticVolumeModel::Relay;
                settings.automatic_packets = true;
                settings.adaptive_jitter = true;
                settings.bitrate_kbps = 128;
            }
            "chain_preset" => settings.voice_chain.apply_preset(chain_preset_from(text()?)?),
            "noise" => match text()? {
                "none" => settings.noise_suppression = false,
                name => {
                    let model = noise_model_from(name)
                        .filter(|model| model.is_built_in())
                        .ok_or_else(|| ApiError::field(field.clone(), "This noise model is not in this copy of Relay."))?;
                    settings.noise_suppression = true;
                    settings.noise_model = model;
                }
            },
            _ => return Err(ApiError::field(field, "There is no such choice.")),
        }
    }
    Ok(())
}

/// The delay estimate the egui page pins at the top: total and each part.
fn delay(settings: &AudioSettings, output_period_ms: Option<f32>) -> Value {
    let budget = settings.voice_delay_budget_for_output(output_period_ms);
    let total = budget.total_ms().map(|(low, high)| json!({"low_ms": low, "high_ms": high}));
    json!({
        "label": budget.label(),
        "total": total,
        "parts": [
            {"name": "Microphone capture", "ms": budget.capture_ms},
            {"name": "Noise suppression", "ms": budget.suppression_ms},
            {"name": "Keep the beginning of words", "ms": budget.speech_start_ms},
            {"name": "Voice codec", "ms": budget.codec_ms},
            {"name": "Playback", "ms": budget.playback_ms},
            {"name": "Clean up what I hear", "ms": budget.incoming_cleanup_ms},
            {"name": "Receive buffer", "min_ms": budget.receive_min_ms, "max_ms": budget.receive_max_ms},
        ],
        "output_period_measured": output_period_ms.is_some(),
    })
}

/// `audio.live`. Levels are places on a meter from -60 to 0 dB (0..1), so
/// quiet speech is visible; push-to-talk and "Always on" have no open level.
pub(crate) fn live(
    listening: bool,
    transmission: TransmissionMode,
    gate: Option<GateReading>,
    chain: Option<ChainMeters>,
) -> Value {
    let place = |rms: f32| (1.0 - db(rms) / METER_FLOOR_DB).clamp(0.0, 1.0);
    json!({
        "listening": listening,
        "meter": gate.map(|gate| json!({
            "level": place(gate.level),
            "open_level": (transmission == TransmissionMode::VoiceActivation && gate.threshold > 0.0)
                .then(|| place(gate.threshold)),
            "speaking": gate.open,
        })),
        "chain_meters": chain.map(|chain| json!({
            "expander": chain.expander_db,
            "de_esser": chain.de_esser_db,
            "compressor": chain.compressor_db,
            "limiter": chain.limiter_db,
        })),
    })
}

fn loss_recovery_name(choice: LossRecovery) -> &'static str {
    match choice {
        LossRecovery::Automatic => "automatic",
        LossRecovery::Always => "always",
        LossRecovery::Off => "off",
    }
}

fn latency_name(mode: LatencyMode) -> &'static str {
    match mode {
        LatencyMode::Adaptive => "automatic",
        LatencyMode::LowLatency => "low_latency",
        LatencyMode::Balanced => "balanced",
        LatencyMode::Custom => "custom",
    }
}

fn chain_preset_name(preset: VoiceChainPreset) -> &'static str {
    match preset {
        VoiceChainPreset::Off => "off",
        VoiceChainPreset::Natural => "natural",
        VoiceChainPreset::Broadcast => "broadcast",
        VoiceChainPreset::Gaming => "gaming",
        VoiceChainPreset::Custom => "custom",
    }
}

fn chain_preset_from(name: &str) -> Result<VoiceChainPreset, ApiError> {
    VoiceChainPreset::CHOICES
        .into_iter()
        .find(|preset| chain_preset_name(*preset) == name)
        .ok_or_else(|| ApiError::field("preset", "Unknown voice chain preset."))
}

/// The serde name of a noise model, the same string saved profiles use.
fn noise_model_name(model: NoiseModel) -> &'static str {
    match model {
        NoiseModel::Enhanced => "enhanced",
        NoiseModel::Balanced => "balanced",
        NoiseModel::Quality => "quality",
        NoiseModel::Standard => "standard",
        NoiseModel::Studio => "studio",
        NoiseModel::WebRtc => "web_rtc",
        NoiseModel::RnNoiseThenWebRtc => "rn_noise_then_web_rtc",
        NoiseModel::WebRtcThenRnNoise => "web_rtc_then_rn_noise",
        NoiseModel::DeepFilter3 => "deep_filter3",
        NoiseModel::DeepFilter3LowLatency => "deep_filter3_low_latency",
        NoiseModel::Gtcrn => "gtcrn",
        NoiseModel::RnNoiseNew => "rn_noise_new",
        NoiseModel::DpdfNet8 => "dpdf_net8",
        NoiseModel::DpdfNet2 => "dpdf_net2",
    }
}

fn noise_model_from(name: &str) -> Option<NoiseModel> {
    NoiseModel::ALL.into_iter().find(|model| noise_model_name(*model) == name)
}

/// `audio.catalog`: every choice with the wording of the egui page, so the
/// TypeScript page holds no audio knowledge of its own.
pub(crate) fn catalog(packet_samples: usize) -> Value {
    let noise_models: Vec<Value> = NoiseModel::ALL
        .into_iter()
        .filter(|model| model.is_built_in())
        // The WebRTC filters need the native call engine.
        .filter(|model| {
            cfg!(feature = "native-rtc")
                || !matches!(model, NoiseModel::WebRtc | NoiseModel::RnNoiseThenWebRtc | NoiseModel::WebRtcThenRnNoise)
        })
        .map(|model| {
            json!({
                "value": noise_model_name(model),
                "label": model.label(),
                "description": model.description(),
                "delay_ms": model.suppression_ms_for(packet_samples),
                "recommended": model == NoiseModel::RECOMMENDED,
            })
        })
        .collect();
    let extra_ms = |model: NoiseModel| {
        model.suppression_ms_for(packet_samples) - NoiseModel::Enhanced.suppression_ms_for(packet_samples)
    };
    json!({
        "transmission": [
            {"value": "voice_activation", "label": "Voice Activity", "description": "Automatically transmit while you are speaking."},
            {"value": "push_to_talk", "label": "Push to Talk", "description": "Only transmit while your shortcut is held."},
            {"value": "continuous", "label": "Always on", "description": "Keep transmitting until you mute your microphone."},
        ],
        "noise": {
            "simple": [
                {"value": "enhanced", "label": "Enhanced (recommended)", "description": "Reduce background noise and keyboard clicks while keeping your voice clear. The shortest delay and the lightest on your PC."},
                {"value": "balanced", "label": "Balanced", "description": format!("A clearer voice than Enhanced when there is noise. Adds about {} ms of delay and uses more processor power.", extra_ms(NoiseModel::Balanced))},
                {"value": "quality", "label": "Quality", "description": format!("The cleanest voice. Adds about {} ms of delay and uses the most processor power. If your PC cannot keep up, Relay switches to a lighter filter by itself.", extra_ms(NoiseModel::Quality))},
                {"value": "none", "label": "None", "description": "No noise filter. Other microphone settings still apply."},
            ],
            "models": noise_models,
            "compare_help": "Use Listen to Myself above to compare. Changes are heard live; Save changes keeps your choice for calls. Enhanced remains the recommended default.",
            "fairness_help": "Automatic volume (Relay / Sonora), speech detection (Silero) and receive buffering are separate controls. Keep them the same for a fair model comparison.",
        },
        "noise_strength": [
            {"value": strength_name(NoiseStrength::Low), "label": "Low", "description": "Low: clicks between your words are softened; your voice is never touched."},
            {"value": strength_name(NoiseStrength::Normal), "label": "Normal", "description": "Normal: clicks between words are removed and softened while you talk; noise that is not voice is lowered."},
            {"value": strength_name(NoiseStrength::High), "label": "High", "description": "High: as quiet as possible while you game or type. Quiet word endings can sound a little thinner."},
        ],
        "automatic_volume_models": [
            {"value": volume_model_name(AutomaticVolumeModel::Relay), "label": "Relay · Standard"},
            {"value": volume_model_name(AutomaticVolumeModel::Sonora), "label": "Sonora · Experimental", "description": "Try an alternative way to keep speech volume even. Use the microphone test to compare. Processes at least 10 ms at a time, including with shorter voice packets."},
        ],
        "latency_modes": [
            {"value": "automatic", "label": "Automatic · 5–80 ms · Recommended"},
            {"value": "low_latency", "label": "Low latency · 10 ms · Stable networks"},
            {"value": "balanced", "label": "Balanced · 40 ms"},
            {"value": "custom", "label": "Custom receive buffer", "min_ms": 5, "max_ms": 120, "step_ms": 5},
        ],
        "latency_help": "Automatic is the default for new profiles. It starts at 20 ms and adapts separately for each speaker, down to 5 ms on stable connections and up to 80 ms when packets arrive unevenly. Low latency uses a fixed 10 ms target with less room for uneven arrival, so use it on a stable wired or local connection. If audio breaks up, choose Automatic or Balanced. These are receive targets, not total call delay.",
        "packet_lengths": [
            {"value": 0, "label": "Automatic"},
            {"value": 120, "label": "2.5 ms · 400 packets/s"},
            {"value": 240, "label": "5 ms · 200 packets/s"},
            {"value": 480, "label": "10 ms · 100 packets/s"},
            {"value": 960, "label": "20 ms · 50 packets/s"},
        ],
        "packet_help": "Automatic uses the microphone block, bitrate and packet loss. Short packets can share one processing block and increase network traffic.",
        "loss_recovery": [
            {"value": "automatic", "label": "Automatic (recommended)", "description": "Turns on by itself when more than 2 in 100 packets go missing, on the voice you receive or as reported by the people who hear you, and off again after a clean minute. With 10 or 20 ms packets it adds about 4 ms of delay while it is on. With 2.5 or 5 ms packets each packet carries copies of the two before it instead: about 1.5 times the bitrate while it is on, and with 5 ms packets listeners may wait up to 10 ms longer."},
            {"value": "always", "label": "Always", "description": "Sends recovery data in every packet: Opus speech recovery in 10 or 20 ms packets (the displayed delay budget includes its extra codec delay), copies of the two packets before it in 2.5 or 5 ms packets."},
            {"value": "off", "label": "Off", "description": "The shortest codec delay. A lost packet is filled in by guessing."},
        ],
        "chain_presets": VoiceChainPreset::CHOICES.into_iter().map(|preset| json!({
            "value": chain_preset_name(preset),
            "label": if preset == VoiceChainPreset::Natural { "Natural (recommended)" } else { preset.label() },
            "description": preset.description(),
        })).collect::<Vec<_>>(),
        "chain_stages": chain_stages(),
        // What a slider's reset button returns to: a new profile's values.
        "defaults": to_json(&AudioSettings::new_profile()),
        "limits": {
            "microphone_gain": [0.0, 4.0],
            "playback_volume": [0.0, 2.0],
            "activation_threshold": [0.001, 0.5],
            "activation_hold_ms": [0, 1000],
            "activation_attack_ms": [0, crate::voice_gate::MAX_ATTACK_MS],
            "activation_release_ms": [0, crate::voice_gate::MAX_RELEASE_MS],
            "push_to_talk_release_ms": [0, crate::voice_gate::MAX_PTT_RELEASE_MS],
            "bitrate_kbps": [16, 128],
            "echo_delay_ms": [0, 250],
            "ducking_volume": [0.0, 1.0],
            "priority_volume": [0.0, 1.0],
            "sound_volume": [0.0, 1.0],
        },
    })
}

fn strength_name(strength: NoiseStrength) -> Value {
    serde_json::to_value(strength).unwrap_or(Value::Null)
}

fn volume_model_name(model: AutomaticVolumeModel) -> Value {
    serde_json::to_value(model).unwrap_or(Value::Null)
}

/// The six voice chain stages with their switch field and sliders, worded as
/// in `voice_chain_ui.rs`. Ranges match `VoiceChainSettings::normalized`.
fn chain_stages() -> Value {
    let slider = |field: &str, label: &str, body: &str, min: f32, max: f32, unit: &str| {
        json!({"field": field, "label": label, "description": body, "min": min, "max": max, "unit": unit})
    };
    json!([
        {"id": "high_pass", "label": "Rumble filter", "description": "Removes low hum, desk bumps and breath pops that no voice needs.",
         "switch": "high_pass", "sliders": [slider("high_pass_hz", "Cutoff", "Higher removes more low sound. 80–100 Hz suits most voices.", 40.0, 200.0, "Hz")]},
        {"id": "expander", "label": "Quiet between words", "description": "Gently lowers breathing and room sound in the gaps.",
         "switch": "expander", "sliders": [
            slider("expander_threshold_db", "Threshold", "Sound below this level is turned down.", -80.0, -20.0, "dB"),
            slider("expander_ratio", "Strength", "How quickly it turns down below the threshold.", 1.0, 8.0, ":1"),
            slider("expander_range_db", "Most reduction", "It never turns down more than this.", 0.0, 40.0, "dB")]},
        {"id": "de_esser", "label": "Soften S sounds", "description": "Tames sharp S, T and hiss sounds.",
         "switch": "de_esser", "sliders": [
            slider("de_esser_hz", "Frequency", "Where your S sounds sit. Lower for deeper voices.", 3000.0, 10000.0, "Hz"),
            slider("de_esser_max_db", "Most reduction", "How much a sharp S can be softened.", 0.0, 18.0, "dB")]},
        {"id": "eq", "label": "Tone", "description": "Shape warmth, clarity and brightness.",
         "switch": "eq", "sliders": [
            slider("eq_warmth_db", "Warmth", "Low end, around 150 Hz.", -12.0, 12.0, "dB"),
            slider("eq_mud_db", "Boxiness", "Lower it if you sound boxy or muffled (around 350 Hz).", -12.0, 12.0, "dB"),
            slider("eq_presence_db", "Clarity", "Raise it so words cut through (around 3.5 kHz).", -12.0, 12.0, "dB"),
            slider("eq_air_db", "Air", "Brightness above 10 kHz.", -12.0, 12.0, "dB")]},
        {"id": "compressor", "label": "Even out volume", "description": "Keeps quiet and loud speech closer together, so you stay clear over game audio.",
         "switch": "compressor", "sliders": [
            slider("compressor_threshold_db", "Threshold", "Speech above this level is turned down.", -60.0, 0.0, "dB"),
            slider("compressor_ratio", "Ratio", "Higher keeps your level steadier.", 1.0, 20.0, ":1"),
            slider("compressor_attack_ms", "Attack", "How fast it reacts to a louder sound.", 0.5, 100.0, "ms"),
            slider("compressor_release_ms", "Release", "How fast it lets go afterwards.", 20.0, 1000.0, "ms"),
            slider("compressor_makeup_db", "Makeup gain", "Brings the overall level back up.", 0.0, 24.0, "dB")]},
        {"id": "limiter", "label": "Peak limiter", "description": "Catches laughs and shouts before they distort.",
         "switch": "limiter", "sliders": [slider("limiter_ceiling_db", "Ceiling", "Nothing goes louder than this.", -12.0, -0.1, "dB")]},
    ])
}

/// Kept so the transmission names in the catalogue stay the serde names.
#[allow(dead_code)]
fn transmission_name(mode: TransmissionMode) -> Value {
    serde_json::to_value(mode).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use relay_fluxer_bridge::relay_host::ErrorCode;

    fn draft() -> AudioDraft {
        AudioDraft::new(AudioSettings::new_profile())
    }

    #[test]
    fn natural_headset_is_a_reversible_draft_and_preserves_input_controls() {
        let mut d = draft();
        d.draft.transmission = TransmissionMode::PushToTalk;
        d.draft.input_device = Some("USB".to_owned());
        d.patch(&json!({"choices":{"headset_natural":true}})).unwrap();
        assert!(!d.draft.noise_suppression && !d.draft.echo_cancellation);
        assert!(d.draft.automatic_packets && d.draft.adaptive_jitter);
        assert!(d.draft.voice_chain.expander && d.draft.voice_chain.limiter);
        assert_eq!(d.draft.input_device.as_deref(), Some("USB"));
        assert_eq!(d.draft.transmission, TransmissionMode::PushToTalk);
        assert_eq!(d.draft.voice_delay_budget().suppression_ms, 0);
        d.discard();
        assert!(d.draft.noise_suppression && d.draft.echo_cancellation);
    }

    #[test]
    fn packet_choice_round_trips_without_overriding_manual_profiles() {
        let mut d = draft();
        assert_eq!(d.snapshot(None)["choices"]["automatic_packets"], true);
        d.patch(&json!({"choices":{"packet_samples":120}})).unwrap();
        let snap = d.snapshot(None);
        assert_eq!(snap["choices"]["automatic_packets"], false);
        assert_eq!(snap["choices"]["packet_samples"], 120);
        assert_eq!(snap["choices"]["block_ms"], 10.0);
        assert!(d.patch(&json!({"choices":{"packet_samples":null}})).is_err());
        d.patch(&json!({"choices":{"packet_samples":0}})).unwrap();
        assert!(d.save().automatic_packets);
        let old: AudioSettings = serde_json::from_str(r#"{"packet_ms":5}"#).unwrap();
        assert!(!old.automatic_packets);
        assert_eq!(old.packet_samples(), 240);
    }

    #[test]
    fn snapshot_has_saved_draft_choices_and_delay() {
        let d = draft();
        let snap = d.snapshot(None);
        assert_eq!(snap["dirty"], false);
        assert_eq!(snap["draft"], snap["saved"]);
        // New profiles: Natural plus expander and de-esser, shown as Custom.
        assert_eq!(snap["choices"]["chain_preset"], "custom");
        assert!(d.draft.voice_chain.expander && d.draft.voice_chain.de_esser);
        assert_eq!(snap["choices"]["noise"], "enhanced");
        assert!(snap["delay"]["label"].as_str().unwrap().ends_with("ms"));
        assert_eq!(snap["delay"]["output_period_measured"], false);
    }

    #[test]
    fn the_live_meter_is_in_decibels_and_only_there_with_a_microphone() {
        let voice = TransmissionMode::VoiceActivation;
        let idle = live(false, voice, None, None);
        assert_eq!(idle, json!({"listening": false, "meter": null, "chain_meters": null}));
        let gate = GateReading { level: 0.1, threshold: 0.01, open: true, ..Default::default() };
        let near = |value: &Value, wanted: f64| (value.as_f64().unwrap() - wanted).abs() < 0.001;
        let now = live(true, voice, Some(gate), None);
        assert!(near(&now["meter"]["level"], 2.0 / 3.0) && near(&now["meter"]["open_level"], 1.0 / 3.0));
        assert_eq!(live(true, TransmissionMode::PushToTalk, Some(gate), None)["meter"]["open_level"], Value::Null);
        assert_eq!(live(true, voice, Some(GateReading::default()), None)["meter"]["level"], 0.0);
        // Every stage the page looks up has a card.
        let chain = live(true, voice, None, Some(ChainMeters::default()));
        let stages = catalog(480)["chain_stages"].clone();
        for id in chain["chain_meters"].as_object().unwrap().keys() {
            assert!(stages.as_array().unwrap().iter().any(|stage| stage["id"] == json!(id)), "{id}");
        }
    }

    #[test]
    fn a_menu_saves_its_own_change_and_leaves_the_draft_and_the_rest_alone() {
        let mut d = draft();
        let before = d.saved.clone();
        d.patch(&json!({"settings": {"bitrate_kbps": 32}})).unwrap();
        let saved = d.patch_saved(&json!({"settings": {"microphone_gain": 0.8}, "choices": {"noise": "none"}})).unwrap();
        assert_eq!(saved, AudioSettings { microphone_gain: 0.8, noise_suppression: false, ..before });
        assert_eq!(d.saved, saved);
        assert_eq!((d.draft.bitrate_kbps, d.draft.microphone_gain, d.draft.noise_suppression), (32, 0.8, false));
        assert!(d.patch_saved(&json!({"choices": {"noise": "nothing"}})).is_err());
        assert_eq!(d.saved, saved);
    }

    #[test]
    fn settings_patch_changes_only_the_draft_and_is_clamped() {
        let mut d = draft();
        d.patch(&json!({"settings": {"bitrate_kbps": 999, "input_device": "USB Mic"}})).unwrap();
        assert_eq!(d.draft.bitrate_kbps, 128, "clamped as when a profile loads");
        assert_eq!(d.draft.input_device.as_deref(), Some("USB Mic"));
        assert_eq!(d.saved.input_device, None);
        assert!(d.dirty());
        let saved = d.save();
        assert_eq!(saved.bitrate_kbps, 128);
        assert!(!d.dirty());
    }

    #[test]
    fn nested_voice_chain_fields_merge_and_mark_custom() {
        let mut d = draft();
        d.patch(&json!({"settings": {"voice_chain": {"eq_air_db": 3.0}}})).unwrap();
        assert_eq!(d.draft.voice_chain.eq_air_db, 3.0);
        assert_eq!(d.snapshot(None)["choices"]["chain_preset"], "custom");
        d.chain_preset(&json!({"preset": "gaming"})).unwrap();
        assert_eq!(d.snapshot(None)["choices"]["chain_preset"], "gaming");
    }

    #[test]
    fn choices_use_the_same_setters_as_the_egui_page() {
        let mut d = draft();
        d.patch(&json!({"choices": {
            "loss_recovery": "always",
            "latency_mode": "balanced",
            "packet_samples": 960,
            "noise": "standard",
            "automatic_sensitivity": false,
        }}))
        .unwrap();
        assert_eq!(d.draft.loss_recovery(), LossRecovery::Always);
        assert_eq!(d.draft.latency_mode(), LatencyMode::Balanced);
        assert_eq!(d.draft.packet_samples(), 960);
        assert!(d.draft.noise_suppression);
        assert_eq!(d.draft.noise_model, NoiseModel::Standard);
        assert!(!d.draft.automatic_sensitivity());
        d.patch(&json!({"choices": {"noise": "none"}})).unwrap();
        assert!(!d.draft.noise_suppression);
    }

    #[test]
    fn a_refused_change_leaves_the_draft_untouched() {
        let mut d = draft();
        let before = d.draft.clone();
        for params in [
            json!({"settings": {"bitrate_kbps": 64, "no_such_field": 1}}),
            json!({"settings": {"bitrate_kbps": 64}, "choices": {"packet_samples": 7}}),
            json!({"settings": {"noise_suppression": "on"}}),
            json!({"settings": {"removed_noise_model": "gtcrn"}}),
            json!({"choices": {"noise": "made_up"}}),
            json!({"extra": true}),
        ] {
            let error = d.patch(&params).unwrap_err();
            assert_eq!(error.code, ErrorCode::BadRequest, "{params}");
            assert_eq!(d.draft, before, "{params}");
        }
    }

    #[test]
    fn noise_suppression_and_speech_start_keep_their_saved_values() {
        // The page can change them like any other setting, but nothing here
        // switches them off by itself: a reset restores the defaults (on).
        let mut d = draft();
        assert!(d.draft.noise_suppression && d.draft.preserve_speech_start);
        d.patch(&json!({"settings": {"bitrate_kbps": 64}})).unwrap();
        assert!(d.draft.noise_suppression && d.draft.preserve_speech_start);
        d.reset();
        assert!(d.draft.noise_suppression && d.draft.preserve_speech_start);
    }

    #[test]
    fn discard_returns_to_the_saved_profile() {
        let mut d = draft();
        d.patch(&json!({"settings": {"playback_volume": 0.5}})).unwrap();
        d.discard();
        assert!(!d.dirty());
    }

    #[test]
    fn catalog_names_round_trip_through_patch() {
        let catalog = catalog(480);
        for model in catalog["noise"]["models"].as_array().unwrap() {
            let mut d = draft();
            d.patch(&json!({"choices": {"noise": model["value"]}})).unwrap();
            assert_eq!(d.snapshot(None)["choices"]["noise"], model["value"]);
        }
        for preset in catalog["chain_presets"].as_array().unwrap() {
            let mut d = draft();
            d.chain_preset(&json!({"preset": preset["value"]})).unwrap();
        }
        for stage in catalog["chain_stages"].as_array().unwrap() {
            let mut d = draft();
            let switch = stage["switch"].as_str().unwrap();
            d.patch(&json!({"settings": {"voice_chain": {switch: true}}})).unwrap();
            for slider in stage["sliders"].as_array().unwrap() {
                let field = slider["field"].as_str().unwrap();
                let max = slider["max"].as_f64().unwrap();
                d.patch(&json!({"settings": {"voice_chain": {field: max + 1000.0}}})).unwrap();
                let value = serde_json::to_value(&d.draft.voice_chain).unwrap()[field].as_f64().unwrap();
                assert!((value - max).abs() < 1e-3, "{field} clamps to the catalogue maximum");
            }
        }
        for strength in catalog["noise_strength"].as_array().unwrap() {
            let mut d = draft();
            d.patch(&json!({"settings": {"noise_strength": strength["value"]}})).unwrap();
        }
        for model in catalog["automatic_volume_models"].as_array().unwrap() {
            let mut d = draft();
            d.patch(&json!({"settings": {"automatic_volume_model": model["value"]}})).unwrap();
        }
        for mode in catalog["transmission"].as_array().unwrap() {
            let mut d = draft();
            d.patch(&json!({"settings": {"transmission": mode["value"]}})).unwrap();
            assert_eq!(serde_json::to_value(d.draft.transmission).unwrap(), mode["value"]);
        }
    }
}
