// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VideoSections.tsx

//! What the Voice & video page has beside the sound's draft: camera and screen share, the LAN profile and squads.
//! These are kept at once.

use crate::relay::components::relay_controls::{choices, said, ChoiceRow, FieldError, FlowOption, Note};
use crate::relay::screens::open_squads;
use css::RelaySettings as styles;
use host::relay::{self, RelayError};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::rc::Rc;
use ui::components::form::Switch;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use view::prelude::*;

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Capture {
    quality: Str,
    fps: u32,
    codec: Str,
    application_audio: bool,
    adaptive_video: bool,
    priority: Str,
    layered_screen: bool,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct VideoSettings {
    camera: Capture,
    screen: Capture,
}

const QUALITIES: [(&str, &str); 6] =
    [("P480", "480p"), ("P720", "720p"), ("P1080", "1080p"), ("P1440", "1440p"), ("P2160", "4K"), ("Source", "Source")];
const RATES: [(&str, &str); 4] = [("15", "15 fps"), ("24", "24 fps"), ("30", "30 fps"), ("60", "60 fps")];
const ENCODERS: [(&str, &str); 3] = [("Auto", "Automatic"), ("Hardware", "Hardware (H.264)"), ("Software", "Software (VP8)")];
const PRIORITIES: [(&str, &str); 3] = [("Auto", "Automatic"), ("Detail", "Keep text sharp"), ("Motion", "Keep motion smooth")];

/// An answer of the core, and how to change what it is about.
pub struct Kept<T: 'static> {
    pub value: State<Option<Rc<T>>>,
    pub error: State<Option<RelayError>>,
    method: &'static str,
}
impl<T> Clone for Kept<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Kept<T> {}
impl<T: DeserializeOwned + PartialEq + 'static> Kept<T> {
    pub fn reload(self) {
        self.ask(self.method, Value::Null);
    }
    /// Asks for something that answers with a new `T`.
    pub fn ask(self, method: &'static str, params: Value) {
        view::spawn(async move {
            match relay::invoke::<Rc<T>>(method, &params).await {
                Ok(value) => self.value.set(Some(value)),
                Err(refused) => self.error.set(Some(refused)),
            }
        });
    }
    /// Asks for a change, then for what became of it.
    pub fn change(self, method: &'static str, params: Value) {
        self.error.set(None);
        view::spawn(async move {
            match relay::invoke::<Value>(method, &params).await {
                Ok(_) => self.reload(),
                Err(refused) => self.error.set(Some(refused)),
            }
        });
    }
}

/// `topic`: what tells that it changed.
pub fn use_kept<T: DeserializeOwned + PartialEq + 'static>(method: &'static str, topic: Option<&'static str>) -> Kept<T> {
    let kept = Kept { value: use_state(|| None), error: use_state(|| None), method };
    use_effect((method, topic), move || {
        kept.reload();
        let told = topic.map(|topic| relay::on_topic(topic, move |_| kept.reload()));
        move || drop(told)
    });
    kept
}

/// Camera, screen share and their encoders.
#[component]
pub fn VideoSection() -> Node {
    let kept = use_kept::<VideoSettings>("video.settings.get", None);
    let error = kept.error.get();
    let Some(video) = kept.value.get() else { return jsx! { <FieldError error={error} /> } };
    let (camera, screen) = (&video.camera, &video.screen);
    let patch = move |of: &'static str, field: &'static str, value: Value| {
        kept.error.set(None);
        kept.ask("video.settings.patch", json!({ of: { field: value } }));
    };
    let row = |id: &'static str, label: &'static str, value: Str, options: Vec<FlowOption>, of: &'static str, field: &'static str| jsx! {
        <ChoiceRow id={id} label={said(label)} value={value} options={options} onChange={move |chosen: Str| {
            patch(of, field, if field == "fps" { chosen.parse::<u32>().unwrap_or_default().into() } else { chosen.as_str().into() });
        }} />
    };
    let switch = |label: &'static str, description: &'static str, on: bool, field: &'static str| jsx! {
        <Switch label={said(label)} description={said(description)} value={on} onChange={move |on: bool| patch("screen", field, on.into())} />
    };
    jsx! {
        <>
            <SettingsSection id="video" title={said("Camera")} description={said("Resolution and frame rate for your next camera session.")}>
                <div className={styles::stack}>
                    <Note>{said("Your camera turns on only while you test it here or share it in a call.")}</Note>
                    {row("camera-quality", "Camera Quality", camera.quality.clone(), choices(&QUALITIES), "camera", "quality")}
                    {row("camera-fps", "Frame rate", camera.fps.to_string().into(), choices(&RATES), "camera", "fps")}
                </div>
            </SettingsSection>
            <SettingsSection id="relay-video-screen" title={said("Screen Share")}>
                <div className={styles::stack}>
                    <Note>{said("Choose a display or application window each time you go live.")}</Note>
                    {row("screen-quality", "Maximum resolution", screen.quality.clone(), choices(&QUALITIES), "screen", "quality")}
                    {row("screen-fps", "Maximum frame rate", screen.fps.to_string().into(), choices(&RATES), "screen", "fps")}
                    {switch("Adapt screen quality automatically", "Lower resolution or frame rate when your connection, your processor or a viewer cannot keep up. Restore quality when conditions improve. Applies to your next share.", screen.adaptive_video, "adaptive_video")}
                    {screen.adaptive_video.then(|| {
                        row("screen-priority", "When screen quality drops", screen.priority.clone(), choices(&PRIORITIES), "screen", "priority")
                    })}
                    {switch("Share Application Audio", "Include the selected window's process audio when screen sharing. You can change this in the share picker.", screen.application_audio, "application_audio")}
                    {switch("Help Viewers on Slow Connections", "Sends your screen as one layered VP9 stream. Viewers whose connection cannot keep up get a half-size or lower frame rate picture instead of a frozen one, and everyone else keeps full quality. Uses the software encoder, which takes more processor time than hardware encoding. Restart sharing to apply.", screen.layered_screen, "layered_screen")}
                    {(screen.layered_screen && screen.codec == "Hardware").then(|| jsx! {
                        <Note>{said("Hardware encoding takes priority. Choose Automatic under Advanced video encoding to send quality layers to viewers.")}</Note>
                    })}
                </div>
            </SettingsSection>
            <SettingsSection id="relay-video-encoding" title={said("Advanced video encoding")} isAdvanced defaultExpanded={false}
                description={said("Select automatic hardware acceleration or a software encoder.")}>
                <div className={styles::stack}>
                    {row("camera-encoder", "Camera encoder", camera.codec.clone(), choices(&ENCODERS), "camera", "codec")}
                    {row("screen-encoder", "Screen share encoder", screen.codec.clone(), choices(&ENCODERS), "screen", "codec")}
                    <Note>{said("Automatic tries hardware H.264 and can fall back to software VP8. Target frame rates depend on your device and connection. Restart sharing to apply changes.")}</Note>
                </div>
            </SettingsSection>
            <FieldError error={error} />
        </>
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct LanProfile {
    on: bool,
    /// A voice setting was changed after it was turned on.
    partly: bool,
    /// The community's server is on the local network.
    suggested: bool,
}

#[component]
pub fn LanProfileSection() -> Node {
    let kept = use_kept::<LanProfile>("lan.profile.get", Some("audio"));
    let error = kept.error.get();
    let Some(lan) = kept.value.get() else { return jsx! { <FieldError error={error} /> } };
    let set = move |on: bool| kept.change("lan.profile.set", json!({"on": on}));
    jsx! {
        <SettingsSection id="relay-lan-profile" title={said("Voice on a local network")} isAdvanced defaultExpanded={lan.on}>
            <div className={styles::stack}>
                <Switch label={said("Use the LAN profile for voice")} description={said("Shortcut: Ctrl + Shift + L while Relay is focused.")}
                    value={lan.on} onChange={set} />
                {(lan.on && lan.partly).then(|| jsx! {
                    <>
                        <Note>{said("You changed a voice setting after turning the LAN profile on, so it is no longer fully applied. Turn it off to restore your earlier values.")}</Note>
                        <div className={styles::row}>
                            <Button small variant={ButtonVariant::Secondary} onClick={move || set(false)}>{said("Restore earlier voice settings")}</Button>
                        </div>
                    </>
                })}
                {(!lan.on && lan.suggested).then(|| jsx! {
                    <Note>{said("This community's server is on your local network, so the LAN profile may suit this call.")}</Note>
                })}
                <FieldError error={error} />
            </div>
        </SettingsSection>
    }
}

#[component]
pub fn SquadsSection() -> Node {
    jsx! {
        <SettingsSection id="relay-squads" title={said("Squads")}
            description={said("Named whisper groups, saved on this PC for each community. Point the whisper at a squad, then hold F8. Ctrl + Shift + S picks the next squad.")}>
            <div className={styles::row}>
                <Button small variant={ButtonVariant::Secondary} onClick={|| open_squads(None)}>{said("Manage squads")}</Button>
            </div>
        </SettingsSection>
    }
}
