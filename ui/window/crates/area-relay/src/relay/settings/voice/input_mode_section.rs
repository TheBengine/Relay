// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VoiceSections.tsx (InputModeSection)

use super::{radio_options, Whole};
use crate::relay::components::relay_controls::{said, LevelMeter, Note, SliderRow};
use crate::relay::state::audio_types::{AudioCatalog, AudioSnapshot};
use crate::relay::state::relay_audio_settings::relay_audio;
use css::RelaySettings as styles;
use host::relay;
use serde::Deserialize;
use serde_json::json;
use std::rc::Rc;
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::radio_group::RadioGroup;
use ui::{Button, ButtonVariant};
use view::prelude::*;
use view::Listen;

#[derive(Deserialize)]
struct Key {
    label: Str,
}

/// The push-to-talk key, and the button that waits for a new one.
#[component]
fn PushToTalkKey(shown: State<Option<Str>>) -> Node {
    let key = shown;
    let recording = use_state(|| false);
    use_effect(recording.get(), move || {
        let window = web::window().expect("a window");
        let pressed = recording.get().then(|| {
            Listener::with(&window, "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
                event.prevent_default();
                recording.set(false);
                view::spawn(async move {
                    if let Ok(chosen) = relay::invoke::<Key>("audio.ptt_key.set", &json!({"code": event.code()})).await {
                        key.set(Some(chosen.label));
                    }
                });
            })
        });
        move || drop(pressed)
    });
    jsx! {
        <div className={styles::row}>
            <span className={styles::sliderLabel}>{said("Push-to-talk key")}": "{key.get().unwrap_or("—".into())}</span>
            <Button variant={ButtonVariant::Secondary} small onClick={move || recording.set(true)} data-flx="relay.voice.ptt.record">
                {said(if recording.get() { "Press a key…" } else { "Change key" })}
            </Button>
        </div>
    }
}

/// How the microphone opens: by voice, by a key, or always.
#[component]
pub fn InputModeSection(snapshot: Rc<AudioSnapshot>, catalog: Rc<AudioCatalog>) -> Node {
    let audio = relay_audio();
    let key = use_state(|| None::<Str>);
    use_effect((), move || view::spawn(async move {
        key.set(relay::invoke::<Key>("audio.ptt_key.get", &()).await.ok().map(|key| key.label));
    }));
    let draft = &snapshot.draft;
    let mode = draft.text("transmission");
    let by_key = mode.as_ref().is_some_and(|mode| mode == "push_to_talk");
    let by_voice = mode.as_ref().is_some_and(|mode| mode == "voice_activation");
    let automatic = snapshot.choices.automatic_sensitivity;
    let whole = |id, label, description, field, step| Whole { id, label, description, field, step, unit: "ms" }.draw(draft, &catalog);
    let threshold = || {
        let (min, max) = catalog.limits_of("activation_threshold");
        jsx! {
            <SliderRow id="threshold" label={said("Input sensitivity")} description={said("Your speech must cross this level before others hear you.")}
                value={draft.number("activation_threshold")} min={min} max={max} scale={100.0} step={0.1} unit="%"
                factoryDefault={catalog.defaults.number("activation_threshold")}
                onChange={move |value: f64| audio.set(json!({"activation_threshold": value}))} />
        }
    };
    jsx! {
        <SettingsSection id="relay-input-mode" title={said("Input mode")}>
            <RadioGroup options={radio_options(&catalog.transmission)} value={mode}
                onChange={move |value: Str| audio.set(json!({"transmission": value}))} data-flx="relay.voice.input-mode.radio" />
            {by_key.then(|| jsx! {
                <div className={styles::stack}>
                    <PushToTalkKey shown={key} />
                    <Note>{said("The key works while Relay is in the background, also in games.")}</Note>
                    {whole("ptt-release", "Release delay", "Keeps the microphone open this long after you let go, so your last word is not cut off.", "push_to_talk_release_ms", 10.0)}
                </div>
            })}
            {by_voice.then(|| jsx! {
                <div className={styles::stack}>
                    <Switch label={said("Automatically determine input sensitivity")} value={automatic}
                        onChange={move |on: bool| audio.choose(json!({"automatic_sensitivity": on}))} data-flx="relay.voice.sensitivity.automatic" />
                    {audio.meter().map(|meter| jsx! { <LevelMeter level={meter.level} marker={meter.open_level} /> })}
                    {(!automatic).then(threshold)}
                </div>
            })}
            {by_voice.then(|| jsx! {
                <SettingsSection id="relay-voice-gate" title={said("Voice activity timing")} isAdvanced
                    description={said("How quickly your microphone opens and closes around speech.")}>
                    {whole("hold", "Hold", "How long the microphone stays open after you stop speaking.", "activation_hold_ms", 10.0)}
                    {whole("attack", "Fade in", "", "activation_attack_ms", 1.0)}
                    {whole("release", "Fade out", "", "activation_release_ms", 5.0)}
                </SettingsSection>
            })}
        </SettingsSection>
    }
}
