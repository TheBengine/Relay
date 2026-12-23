// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/relay/settings/voice/VoiceSections.tsx (InGameSection, ConnectionsSection, TroubleshootingSection)

use super::{percent_slider, setting_switch};
use crate::relay::components::relay_controls::{said, Note};
use crate::relay::state::audio_types::{AudioCatalog, AudioSnapshot};
use crate::relay::state::relay_audio_settings::relay_audio;
use css::RelaySettings as styles;
use host::relay;
use serde::Deserialize;
use serde_json::{json, Value};
use std::rc::Rc;
use ui::dialogs::shared::SettingsSection;
use ui::{Button, ButtonVariant};
use view::prelude::*;

/// The overlay, quieter other apps, whispers and priority speakers.
#[component]
pub fn InGameSection(snapshot: Rc<AudioSnapshot>, catalog: Rc<AudioCatalog>) -> Node {
    let draft = &snapshot.draft;
    jsx! {
        <SettingsSection id="relay-in-game" title={said("In-game voice tools")} isAdvanced
            description={said("Choose an overlay, quieter background apps, whispers or priority speakers.")}>
            {setting_switch(draft, "overlay_enabled", "relay.voice.overlay", "Show speaking overlay",
                "Works with windowed and borderless games; clicks pass through it.")}
            {setting_switch(draft, "ducking_enabled", "relay.voice.ducking", "Lower other applications while someone speaks", "")}
            {draft.is_on("ducking_enabled").then(|| percent_slider("ducking-volume", "Other app volume", "ducking_volume", draft, &catalog))}
            {setting_switch(draft, "whisper_enabled", "relay.voice.whisper", "Enable private whispers (hold F8)",
                "Choose a person, a room or a squad from its voice member menu. Whisper uses a separately verified private conversation; if its keys are unavailable, no whisper audio is sent.")}
            {setting_switch(draft, "priority_enabled", "relay.voice.priority", "Enable priority speakers",
                "Mark a priority speaker from their voice menu. Others get quieter while they talk.")}
            {draft.is_on("priority_enabled").then(|| percent_slider("priority-volume", "Other speakers volume", "priority_volume", draft, &catalog))}
        </SettingsSection>
    }
}

/// How voice reaches the others.
#[component]
pub fn ConnectionsSection(snapshot: Rc<AudioSnapshot>) -> Node {
    let draft = &snapshot.draft;
    jsx! {
        <SettingsSection id="relay-voice-connections" title={said("Advanced audio and voice connections")} isAdvanced
            description={said("Optional device and network tuning. Keep the defaults unless you need a different connection.")}>
            {setting_switch(draft, "low_latency_device", "relay.voice.low-latency-device", "Use the shortest supported Windows audio period",
                "Relay asks the device for its smallest supported shared audio period. If the device cannot use it, Relay automatically uses the normal audio driver. Other apps can keep playing audio.")}
            {setting_switch(draft, "direct_voice_enabled", "relay.voice.direct", "Use a direct connection when faster",
                "Both participants must enable this. Your network address is shared with the other participant. Encrypted voice returns to the server if the direct route fails. Rooms with two people only.")}
            {setting_switch(draft, "local_voice_gateways", "relay.voice.local-gateways", "Share voice traffic on your local network",
                "Relay can choose your PC or another approved PC on the same network to forward encrypted voice for the group. Relay tests the connection first and switches back to the server if it fails.")}
            {setting_switch(draft, "voice_qos", "relay.voice.qos", "Mark voice packets as high priority",
                "Turn off if your router has trouble with it. Applies when you next join a call; the network may ignore this hint.")}
            {setting_switch(draft, "tcp_fallback_enabled", "relay.voice.tcp", "Use TCP voice if UDP is blocked",
                "Relay switches to it only while voice packets cannot get through, and back when they can. Account-free connections always have it.")}
        </SettingsSection>
    }
}

/// The current call's readings while the page is in sight, and the way back to a new profile's settings.
#[component]
pub fn TroubleshootingSection() -> Node {
    #[derive(Default, Deserialize)]
    struct Diagnostics {
        #[serde(default)]
        lines: Vec<Str>,
    }
    let lines = use_state(Vec::<Str>::new);
    use_effect((), move || {
        let watch = |on: bool| view::spawn(async move { drop(relay::invoke::<Value>("audio.diagnostics.watch", &json!({"on": on})).await) });
        let told = relay::on_topic("audio.diagnostics", move |value| lines.set(Diagnostics::deserialize(value).unwrap_or_default().lines));
        let page = web::window().and_then(|window| window.document()).expect("a page");
        let seen = Listener::new(&page, "visibilitychange", with!((page) move |_: web::Event| watch(!page.hidden())));
        watch(!page.hidden());
        move || {
            drop((told, seen));
            watch(false);
        }
    });
    let lines = lines.get();
    let readings = lines.iter().map(|line| jsx! { <div key={line.clone()} className={styles::listRowMeta}>{line.clone()}</div> });
    jsx! {
        <SettingsSection id="relay-troubleshooting" title={said("Troubleshooting")} isAdvanced
            description={said("Check your current call before changing any settings.")}>
            {if lines.is_empty() {
                jsx! { <Note>{said("Join a voice channel to see live connection diagnostics.")}</Note> }
            } else {
                jsx! { <div className={styles::list}>{readings.collect::<Vec<_>>()}</div> }
            }}
            <Button variant={ButtonVariant::Danger} small onClick={|| relay_audio().reset()} data-flx="relay.voice.reset">
                {said("Reset voice and video settings")}
            </Button>
        </SettingsSection>
    }
}
