// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VoiceSections.tsx

//! "Input and output" of Relay's Voice & video settings; "Set up your sound" shows it too. The page's other parts
//! are in the files beside this one. Every control edits the draft.

use crate::relay::components::relay_controls::{choice, ChoiceRow, FlowOption, FieldError, LevelMeter, Note, SliderRow};
use crate::relay::screens::open_sound_setup;
use crate::relay::state::audio_types::{AudioCatalog, AudioSnapshot};
use crate::relay::state::relay_audio_settings::relay_audio;
use base::tr;
use css::RelaySettings as styles;
use host::relay;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;
use ui::dialogs::shared::SettingsSection;
use ui::warning_alert::WarningAlert;
use ui::{Button, ButtonVariant, Trans};
use view::prelude::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Device {
    name: Str,
    #[serde(default)]
    label: Option<Str>,
    #[serde(default)]
    bluetooth: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct DeviceList {
    inputs: Vec<Device>,
    outputs: Vec<Device>,
}

fn device_options(list: &[Device], saved: Option<&Str>) -> Vec<FlowOption> {
    let mut options = vec![choice(Str::default(), "Windows default".into())];
    options.extend(list.iter().map(|device| {
        choice(device.name.clone(), device.label.clone().unwrap_or_else(|| device.name.clone()))
    }));
    if let Some(saved) = saved.filter(|saved| !saved.is_empty() && options.iter().all(|option| option.value != **saved)) {
        let label = if saved.starts_with("wasapi:") {
            "Selected device (not connected)".into()
        } else if options.iter().any(|option| option.label == *saved) {
            saved.clone()
        } else {
            format!("{saved} (not connected)").into()
        };
        options.push(choice(saved.clone(), label));
    }
    options
}

/// Older versions of Relay saved the name of the device. Relay uses the device when only one has that name.
fn listed(list: &[Device], saved: Option<Str>) -> Option<Str> {
    let mut named = list.iter().filter(|device| device.label == saved);
    match (named.next(), named.next()) {
        (Some(device), None) => Some(device.name.clone()),
        _ => saved,
    }
}

/// The PC's microphones and speakers, asked for again when the window comes to the front.
fn use_devices() -> Rc<DeviceList> {
    let devices = use_state(|| Rc::new(DeviceList::default()));
    use_effect((), move || {
        // What was asked for before a newer list came says nothing any more.
        let revision = Rc::new(Cell::new(0u32));
        let refresh = with!((revision) move || {
            revision.set(revision.get() + 1);
            let request = revision.get();
            view::spawn(with!((revision) async move {
                let list = relay::invoke::<DeviceList>("devices.list", &()).await.unwrap_or_default();
                if request == revision.get() {
                    devices.set(Rc::new(list));
                }
            }));
        });
        let told = relay::on_topic("devices", with!((revision) move |value| {
            revision.set(revision.get() + 1);
            devices.set(Rc::new(DeviceList::deserialize(value).unwrap_or_default()));
        }));
        refresh();
        let window = web::window().expect("a window");
        let focus = Listener::new(&window, "focus", move |_: web::Event| refresh());
        move || {
            revision.set(revision.get() + 1);
            drop((told, focus));
        }
    });
    devices.get()
}

/// Devices, volumes, "Listen to Myself" and the guided setup.
#[component]
pub fn InputOutputSection(snapshot: Rc<AudioSnapshot>, catalog: Rc<AudioCatalog>) -> Node {
    let devices = use_devices();
    let audio = relay_audio();
    let draft = &snapshot.draft;
    let input = listed(&devices.inputs, draft.text("input_device"));
    let output = listed(&devices.outputs, draft.text("output_device"));
    let bluetooth = devices.outputs.iter().any(|device| Some(&device.name) == output.as_ref() && device.bluetooth);
    let device = |field: &'static str| {
        move |value: Str| audio.set(json!({ field: (!value.is_empty()).then_some(value) }))
    };
    let volume = |id: &'static str, label: &'static str, field: &'static str| {
        let (min, max) = catalog.limits_of(field);
        jsx! {
            <SliderRow id={id} label={jsx! { <Trans>{label}</Trans> }} value={draft.number(field)} min={min} max={max}
                factoryDefault={catalog.defaults.number(field)} scale={100.0} step={1.0} unit="%"
                onChange={move |value: f64| audio.set(json!({ field: value }))} />
        }
    };
    let listening = audio.listening();
    jsx! {
        <SettingsSection id="audio" title={jsx! { <Trans>"Input and output"</Trans> }}>
            <ChoiceRow id="input-device" label={jsx! { <Trans>"Input device"</Trans> }} options={device_options(&devices.inputs, input.as_ref())}
                value={input.unwrap_or_default()} onChange={device("input_device")} />
            <ChoiceRow id="output-device" label={jsx! { <Trans>"Output device"</Trans> }} options={device_options(&devices.outputs, output.as_ref())}
                value={output.unwrap_or_default()} onChange={device("output_device")} />
            <Note><Trans>"Only Windows default follows system changes. A selected device stays selected and pauses while disconnected."</Trans></Note>
            {bluetooth.then(|| jsx! {
                <WarningAlert title={jsx! { <Trans>"Bluetooth headset"</Trans> }}>
                    <Trans>"Bluetooth headsets switch to a low-quality mode while their microphone is in use, and add delay. A wired headset or a separate microphone sounds better in calls."</Trans>
                </WarningAlert>
            })}
            {volume("input-volume", "Input volume", "microphone_gain")}
            {volume("output-volume", "Output volume", "playback_volume")}
            <div className={styles::card} data-flx="relay.voice.listen">
                <div className={styles::cardHeader}>
                    <div className={styles::cardTitle}><Trans>"Listen to Myself"</Trans></div>
                    <Button variant={listen_variant(listening)} small onClick={move || audio.toggle_listening()} data-flx="relay.voice.listen.toggle">
                        <Trans>{listen_label(listening)}</Trans>
                    </Button>
                </div>
                <Note>
                    <Trans>"Hear your microphone through the same processing as a call, on your selected output device. Only you hear this; nothing is sent or saved. Use headphones to avoid feedback. Changes below are heard immediately; Save changes applies them to calls."</Trans>
                </Note>
                {audio.meter().filter(|_| listening).map(|meter| jsx! { <LevelMeter level={meter.level} marker={meter.open_level} /> })}
                <FieldError error={audio.error()} field="listen" />
            </div>
            <Button variant={ButtonVariant::Secondary} small onClick={|| open_sound_setup(|| ())} data-flx="relay.voice.guided-setup">
                <Trans>"Guided sound setup"</Trans>
            </Button>
        </SettingsSection>
    }
}

pub fn listen_variant(listening: bool) -> ButtonVariant {
    if listening { ButtonVariant::Secondary } else { ButtonVariant::Primary }
}
pub fn listen_label(listening: bool) -> Str {
    if listening { tr!("Stop Listening") } else { tr!("Listen to Myself") }
}

/// Tells the core that the guided setup is over.
pub async fn sound_setup_done(finished: bool) {
    drop(relay::invoke::<Value>("audio.setup.done", &json!({"finished": finished})).await);
}
