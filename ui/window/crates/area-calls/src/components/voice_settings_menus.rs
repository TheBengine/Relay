// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/VoiceSettingsMenus.tsx

// "Switch to standard call" and "Open event sink" never show in Relay. The regions of a direct call come with the
// first message of Fluxer's server; Relay's names none, so only "Automatic" is left.

use super::audio_level_meter::AudioLevelMeter;
use super::hide_own_camera_confirm_modal::HideOwnCameraConfirmModal;
use crate::commands::voice_state_commands::toggle_self_deaf;
use crate::components::relay_camera_preview;
use crate::engine::connection::connection;
use crate::state::relay_call_audio::{relay_call_audio, NoiseChoice, RelayVolume};
use crate::state::relay_devices::{audio_device_label, effective_device, relay_devices};
use crate::state::voice_call_layout::{voice_call_layout, LayoutMode};
use crate::state::voice_prompts::voice_prompts;
use crate::state::voice_settings::{voice_settings, DeviceSetting, ViewSetting};
use base::{tr, Id};
use css::VoiceSettingsMenus as styles;
use host::log::Logger;
use host::timers::Timer;
use icons::{EyeIcon, GearIcon, Weight};
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;
use ::state::app::endpoints;
use ::state::input::input_keybind::{input_keybind, TransmitMode};
use ::state::slots::{MenuFor, OPEN_USER_SETTINGS, OPEN_USER_SETTINGS_SECTION};
use ::state::user::locale_utils::get_formatting_locale;
use ::state::{call_state, voice_states};
use ui::action_menu::{CheckboxItem, MenuGroup, MenuItem, MenuItemRadio, MenuItemSlider, SubMenu};
use ui::commands::modal_commands::{self, modal};
use ui::i18n::Trans;
use ui::utils::percentage_formatting::format_rounded_percentage;
use view::prelude::*;

const LOGGER: Logger = Logger::new("VoiceSettingsMenus");
const INPUT_LEVEL_MIN_DB: f64 = -60.0;
const INPUT_LEVEL_MAX_DB: f64 = 0.0;
const INPUT_LEVEL_EVERY_MS: f64 = 80.0;
const AUTOMATIC_VOICE_REGION_ID: &str = "automatic";

/// `section`: `audio` or `video`.
pub fn open_voice_video_settings(on_close: &Callback, section: Option<&'static str>) {
    on_close.run();
    match section {
        Some(section) => OPEN_USER_SETTINGS_SECTION.call(("voice_video", section.into())),
        None => OPEN_USER_SETTINGS.call(Some("voice_video")),
    }
}

pub fn percent(value: f64) -> Str {
    format_rounded_percentage(&get_formatting_locale(), value).into()
}

#[component]
fn VoiceAudioDeviceSubmenu(which: DeviceSetting) -> Node {
    use_effect((), || relay_devices().refresh());
    let is_input = which == DeviceSetting::Input;
    let fallback = if is_input { tr!("Microphone") } else { tr!("Speaker") };
    let devices = relay_devices().list(which);
    let effective = effective_device(&relay_devices().selected(which), &devices);
    let hint = effective.map_or_else(|| tr!("Default"), |device| audio_device_label(device, fallback.clone()));
    let label = if is_input { tr!("Input device") } else { tr!("Output device") };
    let options = move || {
        let devices = relay_devices().list(which);
        let effective = effective_device(&relay_devices().selected(which), &devices).map(|device| device.id.clone());
        devices.iter().map(|device| {
            let id = device.id.clone();
            jsx! {
                <MenuItemRadio key={&device.id} selected={effective.as_ref() == Some(&device.id)}
                    onSelect={move || relay_devices().select(which, &id)}>
                    {audio_device_label(device, fallback.clone())}
                </MenuItemRadio>
            }
        }).collect::<Vec<_>>().into_node()
    };
    jsx! { <SubMenu label={label} hint={hint} render={options} /> }
}

/// Reads Relay's saved sound settings whenever a menu opens.
fn use_relay_audio() {
    use_effect((), || relay_call_audio().refresh());
}

/// Relay's own noise filter, where the source has profiles for the browser's.
#[component]
fn RelayNoiseSubmenu() -> Node {
    use_relay_audio();
    let audio = relay_call_audio();
    let chosen = audio.noise_choice();
    let hint = audio.noise_choices().into_iter().find(|choice| choice.value == chosen).map(|choice| choice.label);
    let options = move || {
        let chosen = audio.noise_choice();
        audio.noise_choices().into_iter().map(|NoiseChoice { value, label }| jsx! {
            <MenuItemRadio key={&value} selected={chosen == value} onSelect={with!((value) move || audio.set_noise(&value))}>
                {label}
            </MenuItemRadio>
        }).collect::<Vec<_>>().into_node()
    };
    jsx! { <SubMenu label={tr!("Noise suppression")} hint={hint} render={options} /> }
}

/// From -60 to 0 dB, as 0 to 1.
fn normalize_input_level(rms: f64) -> f64 {
    let decibels = 20.0 * rms.max(1e-10).log10();
    ((decibels - INPUT_LEVEL_MIN_DB) / (INPUT_LEVEL_MAX_DB - INPUT_LEVEL_MIN_DB)).clamp(0.0, 1.0)
}

/// Relay has the microphone, not the page, and is asked how strong it is.
#[component]
fn VoiceInputLevelItem() -> Node {
    let level = use_state(|| 0.0_f64);
    use_effect((), move || {
        let asking = Rc::new(Cell::new(false));
        let timer = Timer::every(INPUT_LEVEL_EVERY_MS, move || {
            if asking.replace(true) {
                return;
            }
            let asking = asking.clone();
            view::spawn(async move {
                level.set(relay_call_audio().level().await.map_or(0.0, normalize_input_level));
                asking.set(false);
            });
        });
        move || drop(timer)
    });
    let level = level.get();
    let label = tr!("Input level");
    jsx! {
        <div className={styles::inputLevelItem} data-flx="voice.voice-settings-menus.input-level">
            <div className={styles::inputLevelLabel} data-flx="voice.voice-settings-menus.voice-input-level-item.input-level-label">{&label}</div>
            <AudioLevelMeter level={level} className={Some(styles::inputLevelMeter.into())} role="meter" aria-label={&label} aria-valuemin={0}
                aria-valuemax={100} aria-valuenow={(level * 100.0).round()} data-flx="voice.voice-settings-menus.voice-input-level-item.input-level-meter" />
        </div>
    }
}

#[component]
fn VoiceVolumeItem(which: RelayVolume) -> Node {
    use_relay_audio();
    let label = if which == RelayVolume::Microphone { tr!("Input volume") } else { tr!("Output volume") };
    jsx! {
        <MenuItemSlider label={label} value={relay_call_audio().percent(which)} minValue={0.0} maxValue={which.max_percent()}
            onChange={move |value: f64| relay_call_audio().set_volume(which, value)} onFormat={percent} />
    }
}

#[component]
fn VoiceSettingsMenuItem(on_close: Callback) -> Node {
    jsx! {
        <MenuItem onClick={move || open_voice_video_settings(&on_close, Some("audio"))}>
            <span className={styles::leadingActionLabel} data-flx="voice.voice-settings-menus.voice-settings-menu-item.leading-action-label">
                <GearIcon weight={Weight::Fill} className={styles::icon} data-flx="voice.voice-settings-menus.voice-settings-menu-item.icon" />
                {tr!("Voice settings")}
            </span>
        </MenuItem>
    }
}

/// Of the caret beside the microphone in the user area.
#[component]
pub fn VoiceAudioSettingsMenu(on_close: Callback) -> Node {
    let state = connection().connection_id().and_then(|id| voice_states().get_voice_state_by_connection_id(&id));
    let is_guild_deafened = state.as_ref().is_some_and(|state| state.deaf.or(false));
    let is_deafened = is_guild_deafened || state.as_ref().is_some_and(|state| state.self_deaf.or(false));
    // Relay has a key of its own, which also works in games. The page's own mode would only tell people to hold another key.
    let push_to_talk = |on: bool| {
        if input_keybind().is_push_to_talk_enabled() {
            input_keybind().set_transmit_mode(TransmitMode::VoiceActivity);
        }
        relay_call_audio().set_push_to_talk(on);
    };
    jsx! {
        <>
            <MenuGroup>
                <VoiceAudioDeviceSubmenu which={DeviceSetting::Input} />
                <RelayNoiseSubmenu />
                <VoiceAudioDeviceSubmenu which={DeviceSetting::Output} />
            </MenuGroup>
            <MenuGroup>
                <VoiceVolumeItem which={RelayVolume::Microphone} />
                <VoiceInputLevelItem />
                <VoiceVolumeItem which={RelayVolume::Playback} />
            </MenuGroup>
            <MenuGroup>
                <CheckboxItem checked={relay_call_audio().push_to_talk()} onCheckedChange={push_to_talk}>
                    <Trans>{tr!("Push-to-talk")}</Trans>
                </CheckboxItem>
                <CheckboxItem checked={is_deafened} disabled={is_guild_deafened} onCheckedChange={|_: bool| toggle_self_deaf()}>
                    {if is_guild_deafened { tr!("You were deafened by moderators") } else { tr!("Deafen") }}
                </CheckboxItem>
                <VoiceSettingsMenuItem onClose={on_close} />
            </MenuGroup>
        </>
    }
}

/// Of the caret beside the microphone, or the loudspeaker, of a call.
#[component]
pub fn VoiceDeviceSettingsMenu(which: DeviceSetting, on_close: Callback) -> Node {
    let is_input = which == DeviceSetting::Input;
    jsx! {
        <>
            <MenuGroup>
                <VoiceAudioDeviceSubmenu which={which} />
                {is_input.then(|| jsx! { <RelayNoiseSubmenu /> })}
            </MenuGroup>
            <MenuGroup>
                <VoiceVolumeItem which={if is_input { RelayVolume::Microphone } else { RelayVolume::Playback }} />
                {is_input.then(|| jsx! { <VoiceInputLevelItem /> })}
            </MenuGroup>
            <MenuGroup><VoiceSettingsMenuItem onClose={on_close} /></MenuGroup>
        </>
    }
}

#[component]
fn VoiceCameraDeviceSubmenu() -> Node {
    // Ids that `call.startCamera` knows.
    use_effect((), || relay_devices().refresh());
    let devices = relay_devices().list(DeviceSetting::Camera);
    let stored = voice_settings().device(DeviceSetting::Camera);
    let hint = effective_device(&stored, &devices).map(|device| device.label.clone()).filter(|label| !label.is_empty());
    let options = move || {
        let devices = relay_devices().list(DeviceSetting::Camera);
        let stored = voice_settings().device(DeviceSetting::Camera);
        let effective = effective_device(&stored, &devices).map(|device| device.id.clone());
        devices.iter().map(|device| {
            let id = device.id.clone();
            let label = match device.id.as_str() {
                "default" => tr!("Default"),
                _ if device.label.is_empty() => tr!("Camera"),
                _ => device.label.clone(),
            };
            jsx! {
                <MenuItemRadio key={&device.id} icon={jsx! { <icons::CameraIcon weight={Weight::Fill} className={styles::icon}
                        data-flx="voice.voice-settings-menus.voice-camera-device-submenu.icon" /> }} selected={effective.as_ref() == Some(&device.id)}
                    onSelect={move || voice_settings().set_device(DeviceSetting::Camera, &id)}>
                    {label}
                </MenuItemRadio>
            }
        }).collect::<Vec<_>>().into_node()
    };
    jsx! { <SubMenu label={tr!("Camera")} hint={hint.unwrap_or_else(|| tr!("Default"))} render={options} /> }
}

#[component]
pub fn VoiceCameraSettingsMenu(on_close: Callback) -> Node {
    let preview = with!((on_close) move || {
        on_close.run();
        relay_camera_preview::open();
    });
    jsx! {
        <>
            <MenuGroup>
                <VoiceCameraDeviceSubmenu />
                <CheckboxItem checked={voice_settings().is(ViewSetting::MirrorCamera)}
                    onCheckedChange={|on: bool| voice_settings().set(ViewSetting::MirrorCamera, on)}>
                    {tr!("Mirror camera")}
                </CheckboxItem>
            </MenuGroup>
            <MenuGroup>
                <MenuItem onClick={preview}>
                    <span className={styles::leadingActionLabel} data-flx="voice.voice-settings-menus.voice-camera-settings-menu.leading-action-label">
                        <EyeIcon weight={Weight::Fill} className={styles::icon} data-flx="voice.voice-settings-menus.voice-camera-settings-menu.icon" />
                        <Trans>{tr!("Preview camera")}</Trans>
                    </span>
                </MenuItem>
            </MenuGroup>
            <MenuGroup>
                <MenuItem onClick={move || open_voice_video_settings(&on_close, Some("video"))}>
                    <span className={styles::leadingActionLabel}
                        data-flx="voice.voice-settings-menus.voice-camera-settings-menu.leading-action-label--2">
                        <GearIcon weight={Weight::Fill} className={styles::icon}
                            data-flx="voice.voice-settings-menus.voice-camera-settings-menu.icon--2" />
                        {tr!("Video settings")}
                    </span>
                </MenuItem>
            </MenuGroup>
        </>
    }
}

/// Of a direct call.
#[component]
fn VoiceRegionSubmenu(channel: Id) -> Node {
    let changing = use_state(|| false);
    let region = call_state().get_call(channel).and_then(|call| call.region.clone()).unwrap_or(AUTOMATIC_VOICE_REGION_ID.into());
    let is_automatic = region == AUTOMATIC_VOICE_REGION_ID;
    let choose = move || {
        if changing.get() || is_automatic {
            return;
        }
        changing.set(true);
        view::spawn(async move {
            let body = json!({ "region": AUTOMATIC_VOICE_REGION_ID });
            if let Err(error) = host::http::patch(endpoints::channel_call(channel)).json(&body).done().await {
                LOGGER.error(format!("Failed to update DM call region from more options menu: {error}"));
            }
            changing.set(false);
        });
    };
    let options = move || jsx! {
        <MenuItemRadio selected={is_automatic} disabled={changing.get()} onSelect={choose}>{tr!("Automatic")}</MenuItemRadio>
    };
    let hint = if is_automatic { tr!("Automatic") } else { region };
    jsx! { <SubMenu label={tr!("Voice region")} hint={hint} disabled={changing.get()} render={options} /> }
}

/// The three dots of the control bar.
#[component]
pub fn VoiceMoreOptionsMenu(on_close: Callback) -> Node {
    let call = connection().state();
    let direct = call.channel.filter(|_| call.guild.is_none());
    let checkbox = |setting: ViewSetting, label: Str| jsx! {
        <CheckboxItem checked={voice_settings().is(setting)} onCheckedChange={move |on: bool| voice_settings().set(setting, on)}>
            <Trans>{label}</Trans>
        </CheckboxItem>
    };
    let own_camera = with!((on_close) move |on: bool| {
        if on || voice_prompts().skip_hide_own_camera_confirm() {
            return voice_settings().set(ViewSetting::ShowMyOwnCamera, on);
        }
        on_close.run();
        modal_commands::push(modal(|| jsx! { <HideOwnCameraConfirmModal /> }));
    });
    let grid = |on: bool| voice_call_layout().set_layout_mode(if on { LayoutMode::Grid } else { LayoutMode::Focus });
    jsx! {
        <>
            <MenuGroup>
                {match direct {
                    Some(channel) => jsx! { <VoiceRegionSubmenu channel={channel} /> },
                    None => jsx! {
                        <CheckboxItem checked={voice_call_layout().layout_mode() == LayoutMode::Grid} onCheckedChange={grid}>
                            <Trans>{tr!("Grid view")}</Trans>
                        </CheckboxItem>
                    },
                }}
                <CheckboxItem checked={voice_settings().is(ViewSetting::ShowMyOwnCamera)} onCheckedChange={own_camera}>
                    <Trans>{tr!("Show my own camera")}</Trans>
                </CheckboxItem>
                {checkbox(ViewSetting::ShowMyOwnScreenShare, tr!("Show my screen share"))}
                {checkbox(ViewSetting::ShowScreenSharePreviews, tr!("Show screen share previews"))}
                {checkbox(ViewSetting::ShowNonVideoParticipants, tr!("Show non-video participants"))}
                <CheckboxItem checked={voice_settings().is(ViewSetting::PrioritizeSpeakingParticipants)}
                    onCheckedChange={|on: bool| voice_settings().set(ViewSetting::PrioritizeSpeakingParticipants, on)}>
                    {tr!("Prioritise speakers")}
                </CheckboxItem>
            </MenuGroup>
            <MenuGroup>
                <MenuItem icon={jsx! { <GearIcon weight={Weight::Fill} className={styles::icon}
                        data-flx="voice.voice-settings-menus.voice-more-options-menu.icon--4" /> }}
                    onClick={move || open_voice_video_settings(&on_close, None)}>
                    {tr!("Voice & video settings")}
                </MenuItem>
            </MenuGroup>
        </>
    }
}

pub fn voice_audio_settings_menu(menu: MenuFor<()>) -> Node {
    jsx! { <VoiceAudioSettingsMenu onClose={menu.on_close} /> }
}
