// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/utils/VoiceDeviceManager.ts and state/VoiceDevicePermissionState.ts

// The devices the browser names. Relay asks for no permission here (its sound and camera run outside the page), so
// what asking and confirming a permission does is left out.

use base::{tr, Str};
use host::log::Logger;
use rx::Obs;
use std::cell::{Cell, OnceCell};
use std::collections::HashMap;
use view::prelude::Listener;
use wasm_bindgen::{JsCast, JsValue};

const LOGGER: Logger = Logger::new("VoiceDeviceManager");
const INTERNAL_VIRTUAL_AUDIO_DEVICE_LABELS: [&str; 4] =
    ["fluxer-screen-share", "fluxer screen share", "fluxer-direct-capture", "fluxer direct capture"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceRole {
    Default,
    WindowsDefault,
    Communications,
}
#[derive(Clone, PartialEq, Debug)]
pub struct MediaDevice {
    pub id: Str,
    pub label: Str,
    /// Of microphones and speakers only.
    role: Option<DeviceRole>,
}
impl MediaDevice {
    pub fn named(id: Str, label: Str) -> Self {
        Self { id, label, role: None }
    }
    /// What Windows uses, `label` being that device's name.
    pub fn windows_default(id: Str, label: Str) -> Self {
        Self { id, label, role: Some(DeviceRole::WindowsDefault) }
    }
}
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MediaDevices {
    pub inputs: Vec<MediaDevice>,
    pub outputs: Vec<MediaDevice>,
    pub cameras: Vec<MediaDevice>,
}

/// A device as the browser tells of it.
#[derive(Clone, Debug, Default)]
struct Raw {
    id: String,
    group: String,
    label: String,
}

#[derive(Default)]
pub struct MediaDevicesStore {
    devices: Obs<MediaDevices>,
    is_known: Cell<bool>,
    changes: OnceCell<Listener>,
}

fn cut_prefix<'a>(label: &'a str, prefix: &str) -> Option<&'a str> {
    let head = label.get(..prefix.len()).filter(|head| head.eq_ignore_ascii_case(prefix))?;
    let rest = label[head.len()..].trim_start().strip_prefix('-')?.trim_start();
    Some(rest).filter(|rest| !rest.is_empty())
}
fn is_hardware_id(text: &str) -> bool {
    let hex = |part: &str| part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_hexdigit());
    text.split_once(':').is_some_and(|(vendor, product)| hex(vendor) && hex(product))
}
/// Without the `(046d:0825)` a browser puts behind a name.
fn clean_label(label: &str) -> String {
    let label = label.trim();
    let hardware = label.strip_suffix(')').and_then(|rest| rest.rsplit_once('('));
    match hardware {
        Some((name, id)) if is_hardware_id(id) => name.trim().to_owned(),
        _ => label.to_owned(),
    }
}
fn is_opaque(label: &str) -> bool {
    let bare = label.trim_start_matches(['{', '(']).trim_end_matches(['}', ')']);
    let uuid: Vec<&str> = bare.split('-').collect();
    let is_uuid = uuid.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12])
        && uuid.iter().all(|part| part.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let is_long_code = label.len() >= 24 && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+/=_:-".contains(&byte));
    let is_path = label.starts_with(r"\\?\")
        || label.split_once(":/").is_some_and(|(scheme, _)| !scheme.is_empty() && scheme.bytes().all(|byte| byte.is_ascii_alphabetic()));
    is_hardware_id(label) || is_uuid || is_long_code || is_path
}
fn clean_video_label(label: &str, id: &str) -> String {
    let label = clean_label(label);
    if !id.is_empty() && (label == id || id.len() >= 8 && label.contains(id)) || is_opaque(&label) {
        return String::new();
    }
    label
}
fn wrapped_default(label: &str) -> Option<&str> {
    let head = label.get(..7).filter(|head| head.eq_ignore_ascii_case("default"))?;
    let inner = label[head.len()..].trim_start().strip_prefix('(')?.strip_suffix(')')?;
    Some(inner).filter(|inner| !inner.is_empty())
}
/// What stands behind "Default - "; empty when the browser says only "default".
fn default_endpoint(label: &str) -> Option<String> {
    if let Some(name) = cut_prefix(label, "Default").or_else(|| wrapped_default(label)) {
        return Some(clean_label(name));
    }
    label.eq_ignore_ascii_case("default").then(String::new)
}

fn shape_audio_device(raw: &Raw, by_group: &HashMap<String, String>) -> (Option<DeviceRole>, String) {
    let label = clean_label(&raw.label);
    let sibling = by_group.get(raw.group.trim()).cloned().filter(|label| !label.is_empty());
    match raw.id.trim() {
        "default" => (Some(DeviceRole::Default), default_endpoint(&label).unwrap_or_else(|| sibling.unwrap_or(label))),
        "communications" => {
            let named = cut_prefix(&label, "Communications").map(clean_label);
            (Some(DeviceRole::Communications), named.or(sibling).unwrap_or(label))
        }
        _ => {
            if let Some(name) = cut_prefix(&label, "Default") {
                (Some(DeviceRole::Default), clean_label(name))
            } else if let Some(name) = cut_prefix(&label, "Communications") {
                (Some(DeviceRole::Communications), clean_label(name))
            } else if let Some(name) = wrapped_default(&label) {
                (Some(DeviceRole::Default), clean_label(name))
            } else {
                (None, label)
            }
        }
    }
}

fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    if cfg!(target_arch = "wasm32") { base::time::compare(a, b, "", "{}") } else { a.cmp(b) }
}
/// The default way first, then by name.
fn sort(devices: &mut [MediaDevice]) {
    devices.sort_by(|a, b| {
        let is_default = |device: &MediaDevice| device.id == "default" || device.role == Some(DeviceRole::Default);
        is_default(b).cmp(&is_default(a)).then_with(|| compare(&a.label, &b.label))
    });
}

fn shape_audio_devices(raw: &[Raw]) -> Vec<MediaDevice> {
    let mut by_group = HashMap::new();
    for device in raw {
        let (id, group, label) = (device.id.trim(), device.group.trim(), clean_label(&device.label));
        if !matches!(id, "" | "default" | "communications") && !group.is_empty() && !label.is_empty() {
            by_group.entry(group.to_owned()).or_insert(label);
        }
    }
    let shape = |device: &Raw| {
        let (role, label) = shape_audio_device(device, &by_group);
        MediaDevice { id: device.id.trim().to_owned().into(), label: label.into(), role }
    };
    let mut shaped: Vec<MediaDevice> = raw.iter().filter(|device| !device.id.trim().is_empty()).map(shape).collect();
    if !shaped.iter().any(|device| device.role == Some(DeviceRole::Default)) {
        if let Some(first) = shaped.iter().find(|device| device.role != Some(DeviceRole::Communications)) {
            let default = MediaDevice { id: "default".into(), label: first.label.clone(), role: Some(DeviceRole::Default) };
            shaped.insert(0, default);
        }
    }
    let is_communications = |device: &MediaDevice| device.role == Some(DeviceRole::Communications);
    let named: Vec<Str> =
        shaped.iter().filter(|device| !is_communications(device) && !device.label.is_empty()).map(|device| device.label.clone()).collect();
    let mut kept: Vec<MediaDevice> = Vec::new();
    for device in shaped.into_iter().filter(|device| !is_communications(device) || !named.contains(&device.label)) {
        match kept.iter_mut().find(|known| known.id == device.id) {
            Some(known) if known.label.is_empty() && !device.label.is_empty() => *known = device,
            Some(_) => {}
            None => kept.push(device),
        }
    }
    sort(&mut kept);
    kept
}

fn shape_video_devices(raw: &[Raw]) -> Vec<MediaDevice> {
    let shape = |device: &Raw| {
        let id = device.id.trim();
        MediaDevice { id: id.to_owned().into(), label: clean_video_label(&device.label, id).into(), role: None }
    };
    let mut devices: Vec<MediaDevice> = raw.iter().filter(|device| !device.id.trim().is_empty()).map(shape).collect();
    if !devices.iter().any(|device| device.id == "default") {
        if let Some(first) = devices.first() {
            let default = MediaDevice { id: "default".into(), ..first.clone() };
            devices.insert(0, default);
        }
    }
    sort(&mut devices);
    devices
}

fn media_devices_of_browser() -> Option<js_sys::Object> {
    let navigator = view::dom::window().navigator();
    js_sys::Reflect::get(&navigator, &"mediaDevices".into()).ok()?.dyn_into().ok()
}

async fn enumerate() -> Result<MediaDevices, JsValue> {
    let Some(browser) = media_devices_of_browser() else { return Ok(MediaDevices::default()) };
    let ask: js_sys::Function = js_sys::Reflect::get(&browser, &"enumerateDevices".into())?.dyn_into()?;
    let promise: js_sys::Promise = ask.call0(&browser)?.dyn_into()?;
    let answer = wasm_bindgen_futures::JsFuture::from(promise).await?;
    let (mut inputs, mut outputs, mut cameras) = (Vec::new(), Vec::new(), Vec::new());
    for device in js_sys::Array::from(&answer) {
        let text = |name: &str| js_sys::Reflect::get(&device, &name.into()).ok().and_then(|value| value.as_string()).unwrap_or_default();
        let raw = Raw { id: text("deviceId"), group: text("groupId"), label: text("label") };
        let label = raw.label.trim().to_lowercase();
        let is_internal = INTERNAL_VIRTUAL_AUDIO_DEVICE_LABELS.iter().any(|internal| label.contains(internal));
        match text("kind").as_str() {
            "audioinput" if !is_internal => inputs.push(raw),
            "audiooutput" if !is_internal => outputs.push(raw),
            "videoinput" => cameras.push(raw),
            _ => {}
        }
    }
    Ok(MediaDevices {
        inputs: shape_audio_devices(&inputs),
        outputs: shape_audio_devices(&outputs),
        cameras: shape_video_devices(&cameras),
    })
}

impl MediaDevicesStore {
    pub fn get(&self) -> MediaDevices {
        self.devices.get()
    }
    /// Asks the browser once, and again when a device comes or goes.
    pub fn ensure(&'static self) {
        if self.is_known.replace(true) {
            return;
        }
        if let Some(browser) = media_devices_of_browser() {
            self.changes.get_or_init(|| {
                Listener::new(browser.unchecked_ref(), "devicechange", move |_: web_sys::Event| self.refresh())
            });
        }
        view::spawn(async move {
            match enumerate().await {
                Ok(devices) => self.devices.set(devices),
                Err(error) => {
                    self.is_known.set(false);
                    LOGGER.warn(format!("Could not list the devices: {error:?}"));
                }
            }
        });
    }
    /// `refreshMediaDeviceLists`: one list holds all three kinds.
    pub fn refresh(&'static self) {
        self.is_known.set(false);
        self.ensure();
    }
}

rx::store!(pub fn media_devices() -> MediaDevicesStore = MediaDevicesStore::default(););

/// The chosen device when it is there, else the first.
pub fn effective_device<'a>(stored: &str, devices: &'a [MediaDevice]) -> Option<&'a MediaDevice> {
    devices.iter().find(|device| device.id == stored).or(devices.first())
}
/// `formatVoiceAudioDeviceLabel`
pub fn audio_device_label(device: &MediaDevice, fallback: Str) -> Str {
    let default = match device.role {
        Some(DeviceRole::Default) => Some(tr!("Browser default")),
        Some(DeviceRole::WindowsDefault) => Some(tr!("Windows default")),
        _ => None,
    };
    if let Some(default) = default {
        if device.label.is_empty() {
            return default;
        }
        return tr!("{defaultDeviceLabel} ({endpointLabel})", defaultDeviceLabel = default, endpointLabel = device.label.clone());
    }
    if device.label.is_empty() { fallback } else { device.label.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: &str, group: &str, label: &str) -> Raw {
        Raw { id: id.into(), group: group.into(), label: label.into() }
    }
    fn seen(devices: &[MediaDevice]) -> Vec<(&str, &str)> {
        devices.iter().map(|device| (device.id.as_str(), device.label.as_str())).collect()
    }

    #[test]
    fn windows_names_each_microphone_up_to_three_times() {
        let devices = shape_audio_devices(&[
            raw("b", "2", "Webcam (046d:0825)"),
            raw("default", "1", "Default - Headset (1234:abcd)"),
            raw("communications", "1", "Communications - Headset (1234:abcd)"),
            raw("a", "1", "Headset (1234:abcd)"),
        ]);
        assert_eq!(seen(&devices), [("default", "Headset"), ("a", "Headset"), ("b", "Webcam")]);
        assert_eq!(audio_device_label(&devices[0], "Microphone".into()), "Browser default (Headset)");
    }

    #[test]
    fn a_default_is_made_up_when_none_is_told() {
        assert_eq!(seen(&shape_audio_devices(&[raw("x", "", "Line in")])), [("default", "Line in"), ("x", "Line in")]);
        assert!(shape_audio_devices(&[raw("", "", "")]).is_empty());
        let cameras = shape_video_devices(&[raw("cam", "", "{0f8fad5b-d9cb-469f-a165-70867728950e}")]);
        assert_eq!(seen(&cameras), [("default", ""), ("cam", "")]);
    }
}
