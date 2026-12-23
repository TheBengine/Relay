// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VoiceSections.tsx (DelayBar, QualitySection)

use super::{radio_options, setting_switch, Whole};
use crate::relay::components::relay_controls::{choice, format_number, said, ChoiceRow, FieldError, Note, SliderRow};
use crate::relay::state::audio_types::{AudioCatalog, AudioSnapshot, DelayPart};
use crate::relay::state::relay_audio_settings::relay_audio;
use css::RelaySettings as styles;
use host::relay;
use serde::Deserialize;
use serde_json::json;
use std::rc::Rc;
use ui::dialogs::shared::SettingsSection;
use ui::radio_group::RadioGroup;
use view::prelude::*;

/// Samples in a millisecond.
const PER_MS: f64 = 48.0;
/// Shorter packets are sent again rather than repaired.
const REPAIRED_PACKET: f64 = 480.0;

fn length(part: &DelayPart) -> String {
    let (min, max) = (part.min_ms.unwrap_or(0.0), part.max_ms.unwrap_or(0.0));
    match part.ms {
        Some(ms) => format_number(ms, "ms"),
        None if min == max => format_number(min, "ms"),
        None => format!("{min}–{max} ms"),
    }
}

/// The estimate at the top of the page.
#[component]
pub fn DelayBar(snapshot: Rc<AudioSnapshot>) -> Node {
    let delay = &snapshot.delay;
    let parts = delay.parts.iter().map(|part| jsx! { <span key={part.name.clone()}>{format!("{}: {}", part.name, length(part))}</span> });
    jsx! {
        <div className={styles::delayBar} data-flx="relay.voice.delay-bar">
            <div className={styles::delayTotal}>{said(format!("Expected voice delay: {}", delay.label))}</div>
            <div className={styles::delayParts}>{parts.collect::<Vec<_>>()}</div>
            {relay_audio().route().map(|route| jsx! {
                <Note>{said(format!("Measured voice round trip on the active route: {}. Shown separately, not added to the one-way estimate.", format_number(route.rtt_ms, "ms")))}</Note>
            })}
        </div>
    }
}

/// The current call's packet, processing block and microphone delivery, in samples.
type Timing = (f64, f64, f64);

fn use_timing() -> Option<Timing> {
    #[derive(Deserialize)]
    struct Diagnostics {
        #[serde(default)]
        timing: Option<Timing>,
    }
    let timing = use_state(|| None::<Timing>);
    use_effect((), move || {
        let topic = relay::on_topic("audio.diagnostics", move |value| {
            timing.set(Diagnostics::deserialize(value).ok().and_then(|told| told.timing));
        });
        move || drop(topic)
    });
    timing.get()
}

/// What one hears, and the choices between short delay and few gaps.
#[component]
pub fn QualitySection(snapshot: Rc<AudioSnapshot>, catalog: Rc<AudioCatalog>) -> Node {
    let audio = relay_audio();
    let (draft, choices) = (&snapshot.draft, &snapshot.choices);
    let timing = use_timing().filter(|_| !snapshot.dirty);
    let samples = timing.map_or(choices.packet_samples, |timing| timing.0);
    let block_ms = timing.map_or(choices.block_ms, |timing| timing.1 / PER_MS);
    let (packet, block, filter) = (format_number(samples / PER_MS, "ms"), format_number(block_ms, "ms"), format_number(choices.filter_ms, "ms"));
    let now = if timing.is_some() { "Current call" } else { "Starting values" };
    let microphone = timing.filter(|timing| timing.2 > 0.0).map(|timing| {
        jsx! { <>" · "{said(format!("Microphone delivers {} at a time", format_number(timing.2 / PER_MS, "ms")))}</> }
    });
    let custom = catalog.latency_modes.iter().find(|mode| mode.option.value == "custom" && choices.latency_mode == "custom");
    let latency = catalog.latency_modes.iter().map(|mode| choice(mode.option.value.clone(), mode.option.label.clone()));
    let lengths = catalog.packet_lengths.iter().map(|length| choice(length.value.to_string().into(), length.label.clone()));
    let length = if choices.automatic_packets { 0.0 } else { choices.packet_samples };
    jsx! {
        <>
            <SettingsSection id="relay-what-you-hear" title={said("What you hear")}>
                {setting_switch(draft, "level_voices", "relay.voice.level-voices", "Make everyone the same volume",
                    "Level each person you hear toward the same loudness, before their own volume.")}
                {setting_switch(draft, "clean_incoming", "relay.voice.clean-incoming", "Clean up what I hear",
                    "Remove noise from incoming voices. Adds about 67 ms to what you hear.")}
            </SettingsSection>
            <SettingsSection id="relay-delay-quality" title={said("Voice delay and connection stability")} isAdvanced>
                <ChoiceRow id="receive-latency" label={said("Receive latency")} description={catalog.latency_help.clone()} value={choices.latency_mode.clone()}
                    options={latency.collect::<Vec<_>>()} onChange={move |mode: Str| audio.choose(json!({"latency_mode": mode}))} />
                {custom.map(|custom| jsx! {
                    <SliderRow id="jitter" label={said("Receive buffer")} value={draft.number("jitter_ms")} min={custom.min_ms.unwrap_or(5.0)}
                        max={custom.max_ms.unwrap_or(120.0)} step={custom.step_ms.unwrap_or(5.0)} unit="ms" factoryDefault={40.0}
                        onChange={move |value: f64| audio.set(json!({"jitter_ms": value.round()}))} />
                })}
                <ChoiceRow id="packet-length" label={said("Audio per packet")} description={catalog.packet_help.clone()} value={length.to_string()}
                    options={lengths.collect::<Vec<_>>()}
                    onChange={move |samples: Str| audio.choose(json!({"packet_samples": samples.parse::<u32>().unwrap_or(0)}))} />
                <Note>{said(now)}" · "{said(format!("Packet {packet} · Processing block {block} · Filter delay {filter}"))}{microphone}</Note>
                <div className={styles::sliderLabel}>{said("Help others hear me through brief network losses")}</div>
                <RadioGroup options={radio_options(&catalog.loss_recovery)} value={choices.loss_recovery.clone()}
                    onChange={move |value: Str| audio.choose(json!({"loss_recovery": value}))} data-flx="relay.voice.loss-recovery" />
                {(choices.loss_recovery != "off" && samples < REPAIRED_PACKET).then(|| jsx! {
                    <Note>{said("With 2.5 or 5 ms packets, recovery sends copies of the two packets before each packet while it is on, at about 1.5 times the bitrate. Listeners on an older Relay hear the packets as usual, without the copies.")}</Note>
                })}
                {Whole { id: "bitrate", label: "Bitrate", description: "", field: "bitrate_kbps", step: 8.0, unit: "kbps" }.draw(draft, &catalog)}
                <FieldError error={audio.error()} field="choices" />
            </SettingsSection>
        </>
    }
}
