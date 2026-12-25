// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VoiceSections.tsx (ProcessingSection, VoiceChainSection)

use super::{description_of, radio_options, row_options, setting_switch};
use crate::relay::components::relay_controls::{choice, said, ChoiceRow, FieldError, Note, SliderRow};
use crate::relay::state::audio_types::{AudioCatalog, AudioSettings, AudioSnapshot, ChainSlider, ChainStage};
use crate::relay::state::relay_audio_settings::relay_audio;
use css::RelaySettings as styles;
use serde_json::{json, Value};
use std::rc::Rc;
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::radio_group::RadioGroup;
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// Background noise, the beginning of words, volume and echo.
#[component]
pub fn ProcessingSection(snapshot: Rc<AudioSnapshot>, catalog: Rc<AudioCatalog>) -> Node {
    let audio = relay_audio();
    let draft = &snapshot.draft;
    let noise = snapshot.choices.noise.clone();
    let enhanced = noise == "enhanced";
    let simple = catalog.noise.simple.iter().any(|choice| choice.value == noise).then(|| noise.clone());
    let models = &catalog.noise.models;
    let removed = draft.text("removed_noise_model").filter(|removed| enhanced && !removed.is_empty()).map(|removed| {
        models.iter().find(|model| model.value == removed).map_or(removed, |model| model.label.clone())
    });
    let choose_noise = move |value: Str| audio.choose(json!({"noise": value}));
    let compare = std::iter::once(choice("none".into(), "None · No noise filter".into()))
        .chain(models.iter().map(|model| choice(model.value.clone(), format!("{} · ~{} ms", model.label, model.delay_ms).into())));
    let model = models.iter().find(|model| model.value == noise).map(|model| jsx! {
        <>
            <Note>{model.description.clone()}</Note>
            <Note>{said(format!("Estimated added filter delay: {} ms. Includes model buffering and worker handoff; your audio devices add more delay.", model.delay_ms))}</Note>
        </>
    });
    let strength = draft.text("noise_strength");
    let volume_model = draft.text("automatic_volume_model");
    jsx! {
        <SettingsSection id="relay-processing" title={said("Voice processing")} description={said("Clean up background noise and speaker echo.")}>
            <div className={styles::stack}>
                <Button small variant={ButtonVariant::Secondary} disabled={audio.busy()}
                    onClick={move || audio.choose(json!({"headset_natural": true}))} data-flx="relay.voice.headset-natural">
                    {said("Natural voice for headphones")}
                </Button>
                <Note>{said("For a quiet room. Turns off noise suppression and echo cancellation, uses light compression, automatic packets and 128 kbps. Use headphones to avoid echo. Save to apply.")}</Note>
            </div>
            <RadioGroup options={radio_options(&catalog.noise.simple)} value={simple.clone()} onChange={choose_noise} data-flx="relay.voice.noise.radio" />
            {removed.map(|removed| jsx! {
                <Note>{said(format!("{removed} is no longer included in Relay, so your saved choice now uses Enhanced."))}</Note>
            })}
            {enhanced.then(|| jsx! {
                <ChoiceRow id="noise-strength" label={said("Enhanced strength")} description={description_of(&catalog.noise_strength, strength.as_ref())}
                    value={strength.clone().unwrap_or_default()} options={row_options(&catalog.noise_strength)}
                    onChange={move |value: Str| audio.set(json!({"noise_strength": value}))} />
            })}
            <SettingsSection id="relay-compare-models" title={said("Compare voice models")} description={catalog.noise.compare_help.clone()}
                isAdvanced defaultExpanded={simple.is_none()}>
                <ChoiceRow id="noise-model" label={said("Voice model")} value={noise.clone()} options={compare.collect::<Vec<_>>()} onChange={choose_noise} />
                {model}
                <Note>{catalog.noise.fairness_help.clone()}</Note>
            </SettingsSection>
            {setting_switch(draft, "preserve_speech_start", "relay.voice.preserve-speech-start", "Keep the beginning of words",
                "Voice Activity includes the preceding 10 ms so quiet word beginnings are not cut off (20 ms with 20 ms packets). Adds that much speech delay; never records a push-to-talk lead-in.")}
            {setting_switch(draft, "automatic_microphone_volume", "relay.voice.auto-volume", "Keep microphone volume even",
                "Boost quieter speech automatically and limit loud peaks.")}
            {draft.is_on("automatic_microphone_volume").then(|| jsx! {
                <ChoiceRow id="auto-volume-model" label={said("Volume model")}
                    description={description_of(&catalog.automatic_volume_models, volume_model.as_ref())}
                    value={volume_model.clone().unwrap_or_default()} options={row_options(&catalog.automatic_volume_models)}
                    onChange={move |value: Str| audio.set(json!({"automatic_volume_model": value}))} />
            })}
            {setting_switch(draft, "echo_cancellation", "relay.voice.echo", "Echo cancellation",
                "Reduce speaker echo. Relay adapts automatically; headphones usually need no correction.")}
            {setting_switch(draft, "compare_silero_vad", "relay.voice.silero", "Compare speech detection",
                "Show Silero's speech estimate during a call or microphone test. It does not change your sound or decide when you transmit.")}
            <FieldError error={audio.error()} field="choices.noise" />
        </SettingsSection>
    }
}

fn set_chain(field: &str, value: Value) {
    relay_audio().set(json!({"voice_chain": { field: value }}));
}

fn chain_slider(slider: &ChainSlider, chain: &AudioSettings, defaults: &AudioSettings) -> Node {
    let ChainSlider { field, label, description, min, max, unit } = slider.clone();
    let id = format!("chain-{field}");
    let (value, default) = (chain.number(&field), defaults.number(&field));
    let key = field.clone();
    jsx! {
        <SliderRow key={key} id={id} label={label} description={description} value={value} min={min} max={max} unit={unit}
            factoryDefault={default} onChange={move |value: f64| set_chain(&field, value.into())} />
    }
}

fn chain_stage(stage: &ChainStage, chain: &AudioSettings, defaults: &AudioSettings) -> Node {
    let audio = relay_audio();
    let id = &stage.id;
    let on = chain.is_on(&stage.switch);
    let working = audio.chain_meters().get(id).filter(|_| on).map(|turned_down| match *turned_down {
        turned_down if turned_down < 0.5 => Str::Static("Not working right now"),
        turned_down => format!("Turning down {} dB", turned_down.round()).into(),
    });
    let switch = stage.switch.clone();
    jsx! {
        <div key={id.clone()} className={styles::card} data-flx={format!("relay.voice.chain.{id}")}>
            <Switch label={stage.label.clone()} description={stage.description.clone()} value={on}
                onChange={move |on: bool| set_chain(&switch, on.into())} data-flx={format!("relay.voice.chain.{id}.switch")} />
            {working.map(|text| jsx! { <Note>{said(text)}</Note> })}
            {on.then(|| jsx! {
                <SettingsSection id={format!("relay-voice-chain-{id}-adjust")} title={said("Adjust")} isAdvanced>
                    {stage.sliders.iter().map(|slider| chain_slider(slider, chain, defaults)).collect::<Vec<_>>()}
                </SettingsSection>
            })}
        </div>
    }
}

/// The voice chain: presets, and a card for each stage.
#[component]
pub fn VoiceChainSection(snapshot: Rc<AudioSnapshot>, catalog: Rc<AudioCatalog>) -> Node {
    let audio = relay_audio();
    let (chain, defaults) = (snapshot.draft.voice_chain(), catalog.defaults.voice_chain());
    let preset = snapshot.choices.chain_preset.clone();
    let custom = preset == "custom";
    jsx! {
        <SettingsSection id="relay-voice-chain" title={said("Voice chain")}
            description={said("Polish how you sound, like a streaming setup. Every stage works instantly, so it adds no delay.")}>
            <RadioGroup options={radio_options(&catalog.chain_presets)} value={(!custom).then_some(preset)}
                onChange={move |preset: Str| audio.choose_preset(preset)} data-flx="relay.voice.chain.presets" />
            {custom.then(|| jsx! { <Note>{said("Custom: you changed a preset. Pick one above to start again from it.")}</Note> })}
            {audio.meter().is_none().then(|| jsx! { <Note>{said("Start Listen to Myself or join a call to see each stage working.")}</Note> })}
            {catalog.chain_stages.iter().map(|stage| chain_stage(stage, &chain, &defaults)).collect::<Vec<_>>()}
        </SettingsSection>
    }
}
