// SPDX-License-Identifier: AGPL-3.0-or-later
// From ui/fluxer/relay/voice/RelayDevices.ts and fluxer_app/src/features/voice/utils/{VoiceDeviceManager, VoiceMessageDescriptors}.ts

// The microphones, speakers and cameras in the menus of a call. Relay's sound and camera run outside the page, with a list,
// names and a saved choice of their own.

use super::voice_settings::DeviceSetting;
use base::{tr, Str};
use host::log::Logger;
use rx::Obs;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::Cell;

const LOGGER: Logger = Logger::new("RelayDevices");
pub const DEFAULT_DEVICE: &str = "default";

#[derive(Clone, PartialEq, Debug)]
pub struct MediaDevice {
    pub id: Str,
    pub label: Str,
    /// Whatever Windows uses, `label` being that device's name.
    is_windows_default: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Listed {
    device_id: Str,
    label: Str,
    is_default: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Inventory {
    audio_inputs: Vec<Listed>,
    audio_outputs: Vec<Listed>,
    cameras: Vec<Listed>,
    selected_audio_input_id: Option<Str>,
    selected_audio_output_id: Option<Str>,
}

#[derive(Default)]
pub struct RelayDevices {
    inventory: Obs<Inventory>,
    revision: Cell<u32>,
    listening: Cell<bool>,
}

impl RelayDevices {
    /// Asks for the list again; called whenever a menu opens.
    pub fn refresh(&'static self) {
        if !self.listening.replace(true) {
            host::relay::on_topic("devices", |list| {
                self.next();
                self.accept(list);
            })
            .forever();
        }
        let asked = self.next();
        view::spawn(async move {
            match host::relay::invoke::<Value>("devices.list", &json!({})).await {
                Ok(list) if asked == self.revision.get() => self.accept(&list),
                Ok(_) => {}
                Err(error) => LOGGER.warn(format!("Could not list the devices: {error}")),
            }
        });
    }
    fn next(&self) -> u32 {
        self.revision.set(self.revision.get().wrapping_add(1));
        self.revision.get()
    }
    fn accept(&self, list: &Value) {
        self.inventory.set(Inventory::deserialize(list).unwrap_or_default());
    }

    /// The default first, then every device.
    pub fn list(&self, which: DeviceSetting) -> Vec<MediaDevice> {
        self.inventory.with(|all| {
            let listed = match which {
                DeviceSetting::Input => &all.audio_inputs,
                DeviceSetting::Output => &all.audio_outputs,
                DeviceSetting::Camera => &all.cameras,
            };
            let usual = listed.iter().find(|device| device.is_default).map(|device| device.label.clone()).unwrap_or_default();
            let devices = listed.iter().map(|device| MediaDevice {
                id: device.device_id.clone(),
                label: device.label.clone(),
                is_windows_default: false,
            });
            let default = MediaDevice { id: DEFAULT_DEVICE.into(), label: usual, is_windows_default: true };
            std::iter::once(default).chain(devices).collect()
        })
    }
    /// The saved microphone or speaker, also while it is not connected.
    pub fn selected(&self, which: DeviceSetting) -> Str {
        let id = self.inventory.with(|all| match which {
            DeviceSetting::Input => all.selected_audio_input_id.clone(),
            DeviceSetting::Output => all.selected_audio_output_id.clone(),
            DeviceSetting::Camera => None,
        });
        id.filter(|id| !id.is_empty()).unwrap_or(DEFAULT_DEVICE.into())
    }
    /// Used at once, also in a running call, and saved by Relay. `which`: the microphone or the speaker.
    pub fn select(&self, which: DeviceSetting, id: &Str) {
        let kind = if which == DeviceSetting::Input { "input" } else { "output" };
        let choice = json!({ "kind": kind, "id": Some(id.as_str()).filter(|id| *id != DEFAULT_DEVICE) });
        view::spawn(async move {
            if let Err(error) = host::relay::invoke::<Value>("devices.select", &choice).await {
                LOGGER.error(format!("Could not switch device: {error}"));
            }
        });
    }
}

rx::store!(pub fn relay_devices() -> RelayDevices = RelayDevices::default(););

/// The chosen device when it is there, else the first.
pub fn effective_device<'a>(stored: &str, devices: &'a [MediaDevice]) -> Option<&'a MediaDevice> {
    devices.iter().find(|device| device.id == stored).or(devices.first())
}
/// `formatVoiceAudioDeviceLabel`
pub fn audio_device_label(device: &MediaDevice, fallback: Str) -> Str {
    match (device.is_windows_default, device.label.is_empty()) {
        (true, true) => tr!("Windows default"),
        (true, false) => {
            tr!("{defaultDeviceLabel} ({endpointLabel})", defaultDeviceLabel = tr!("Windows default"), endpointLabel = device.label.clone())
        }
        (false, true) => fallback,
        (false, false) => device.label.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_stands_first_and_names_its_device() {
        let devices = RelayDevices::default();
        let name = |devices: &RelayDevices| audio_device_label(&devices.list(DeviceSetting::Input)[0], "Microphone".into());
        assert_eq!(name(&devices), "Windows default");
        devices.accept(&json!({
            "audioInputs": [{ "deviceId": "a", "label": "Webcam" }, { "deviceId": "b", "label": "Headset", "isDefault": true }],
            "selectedAudioInputId": "a", "selectedAudioOutputId": null
        }));
        assert_eq!(name(&devices), "Windows default (Headset)");
        assert_eq!(devices.list(DeviceSetting::Input).iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["default", "a", "b"]);
        assert_eq!((devices.selected(DeviceSetting::Input).as_str(), devices.selected(DeviceSetting::Output).as_str()), ("a", "default"));
    }
}
