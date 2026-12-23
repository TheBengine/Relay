// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{StreamSettingsMenuContent.tsx, ActiveScreenShareMenu.tsx}, the menu for sharing
// in VoiceControlBar.tsx and what it uses of utils/ScreenShareOptions.ts

// Choices about the sound that is shared, and what changes a running share, never show in Relay: its engine captures
// outside the page. The streaming mode is only kept, as in the present window.

use super::voice_settings_menus::open_voice_video_settings;
use crate::engine::own_media::stop_screen_share;
use crate::relay::call_state::relay_call_state;
use crate::relay::share_picker::{self, PickerMode};
use crate::state::voice_settings::voice_settings;
use base::tr;
use css::StreamSettingsMenuContent as styles;
use css::VoiceControlBar as control_bar;
use host::log::Logger;
use icons::{AtomIcon, GearIcon, MonitorPlayIcon, StopCircleIcon, Weight};
use serde_json::Value;
use ::state::app::limit_resolver_adapter::resolve;
use ::state::runtime_config;
use ui::action_menu::{CheckboxItem, MenuGroup, MenuGroupLabel, MenuItem, MenuItemRadio, SubMenu};
use ui_base::theme::rem_from_px;
use view::prelude::*;

const LOGGER: Logger = Logger::new("ActiveScreenShareMenu");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StreamingMode {
    Gaming,
    Screenshare,
    Custom,
}
impl StreamingMode {
    const fn name(self) -> &'static str {
        match self {
            Self::Gaming => "gaming",
            Self::Screenshare => "screenshare",
            Self::Custom => "custom",
        }
    }
}

/// Names, heights and labels, lowest first. The lowest is never offered.
const RESOLUTIONS: [(&str, f64, &str); 6] = [
    ("low_240p", 240.0, "480p"),
    ("low_480p", 480.0, "480p"),
    ("medium", 720.0, "720p"),
    ("high", 1080.0, "1080p"),
    ("ultra", 1440.0, "1440p"),
    ("source", 2160.0, ""),
];
const FRAME_RATES: [f64; 4] = [15.0, 30.0, 60.0, 120.0];

/// What this account may send: height and pictures a second.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Caps {
    height: f64,
    frame_rate: f64,
}
const BASE_CAPS: Caps = Caps { height: 720.0, frame_rate: 30.0 };
const FULL_CAPS: Caps = Caps { height: 2160.0, frame_rate: 120.0 };
impl Caps {
    fn current() -> Self {
        if resolve("feature_higher_video_quality", 0.0) > 0.0 {
            return FULL_CAPS;
        }
        Self {
            height: resolve("max_screen_share_resolution", BASE_CAPS.height),
            frame_rate: resolve("max_screen_share_frame_rate", BASE_CAPS.frame_rate),
        }
    }
    fn cap_resolution(self, index: usize) -> usize {
        (0..=index).rev().find(|index| RESOLUTIONS.get(*index).is_some_and(|(_, height, _)| *height <= self.height)).unwrap_or(0)
    }
    fn cap_frame_rate(self, rate: f64) -> f64 {
        FRAME_RATES.into_iter().rev().find(|known| *known <= rate && *known <= self.frame_rate).unwrap_or(15.0)
    }
}

/// Which resolution and speed a mode sends.
fn quality(mode: StreamingMode, stored: (usize, f64), caps: Caps) -> (usize, f64) {
    let (resolution, rate) = match mode {
        StreamingMode::Gaming => (4, 60.0),
        StreamingMode::Screenshare => (3, 30.0),
        StreamingMode::Custom => stored,
    };
    (caps.cap_resolution(resolution), caps.cap_frame_rate(rate))
}
fn resolution_label(index: usize) -> Str {
    match RESOLUTIONS.get(index) {
        Some((_, _, label)) if !label.is_empty() => (*label).into(),
        _ => tr!("Source"),
    }
}
fn stored_mode() -> StreamingMode {
    match voice_settings().text("streamingMode", "screenshare").as_str() {
        "gaming" => StreamingMode::Gaming,
        "custom" => StreamingMode::Custom,
        _ => StreamingMode::Screenshare,
    }
}
fn stored_quality() -> (usize, f64) {
    let name = voice_settings().text("screenshareResolution", "medium");
    let index = RESOLUTIONS.iter().position(|(known, ..)| name == *known).unwrap_or(2);
    (index, voice_settings().number("videoFrameRate", 30.0))
}
fn shows_premium() -> bool {
    !runtime_config().is_self_hosted() || runtime_config().premium_enabled()
}

/// Keeps what is picked; the other half stays what it is now, also when a ready-made mode set it.
fn pick(resolution: Option<usize>, frame_rate: Option<f64>) {
    let caps = Caps::current();
    let (mode, stored) = rx::untracked(|| (stored_mode(), stored_quality()));
    let now = quality(mode, stored, caps);
    let kept = quality(StreamingMode::Custom, stored, caps);
    let next = (resolution.unwrap_or(now.0), frame_rate.unwrap_or(now.1));
    if next == now {
        return;
    }
    let mut changes: Vec<(&'static str, Value)> = vec![("streamingMode", "custom".into())];
    if resolution.is_some() || kept.0 != now.0 {
        changes.extend(RESOLUTIONS.get(next.0).map(|(name, ..)| ("screenshareResolution", (*name).into())));
    }
    if frame_rate.is_some() || kept.1 != now.1 {
        changes.push(("videoFrameRate", next.1.into()));
    }
    voice_settings().update(&changes);
}

fn quality_row(label: Str, is_premium: bool, row: &'static str, badge: &'static str) -> Node {
    let flx = |what: &str, which: &str| format!("voice.stream-settings-menu-content.{what}{which}");
    jsx! {
        <span className={styles::row} data-flx={flx("row", row)}>
            <span className={styles::rowLabel} data-flx={flx("row-label", row)}>{label}</span>
            {is_premium.then(|| jsx! {
                <span aria-hidden={true} className={styles::premiumBadge} data-flx={flx("premium-badge", badge)}>
                    <AtomIcon weight={Weight::Fill} size={rem_from_px(12.0)} data-flx="voice.stream-settings-menu-content.premium-badge.atom-icon" />
                </span>
            })}
        </span>
    }
}

fn resolutions() -> Node {
    let (caps, premium) = (Caps::current(), shows_premium());
    let selected = quality(stored_mode(), stored_quality(), caps).0.max(1);
    let offered = RESOLUTIONS.iter().enumerate().skip(1).filter(|(index, (_, height, _))| *index == selected || *height <= caps.height || premium);
    let options = offered.map(|(index, (name, height, _))| {
        let is_locked = *height > caps.height;
        let choose = move || {
            if !is_locked {
                pick(Some(index), None);
            }
        };
        jsx! {
            <MenuItemRadio key={*name} selected={index == selected} onSelect={choose}>
                {quality_row(resolution_label(index), premium && *height > BASE_CAPS.height, "", "--2")}
            </MenuItemRadio>
        }
    });
    jsx! { <MenuGroup>{options.collect::<Vec<_>>()}</MenuGroup> }
}

fn frame_rates() -> Node {
    let (caps, premium) = (Caps::current(), shows_premium());
    let selected = quality(stored_mode(), stored_quality(), caps).1;
    let offered = FRAME_RATES.into_iter().filter(|rate| *rate == selected || *rate <= caps.frame_rate || premium);
    let options = offered.map(|rate| {
        let choose = move || {
            if rate <= caps.frame_rate {
                pick(None, Some(rate));
            }
        };
        jsx! {
            <MenuItemRadio key={rate as u32} selected={rate == selected} onSelect={choose}>
                {quality_row(tr!("{frameRate} FPS", frameRate = rate), premium && rate > BASE_CAPS.frame_rate, "--2", "--3")}
            </MenuItemRadio>
        }
    });
    jsx! { <MenuGroup>{options.collect::<Vec<_>>()}</MenuGroup> }
}

/// How the screen is to be sent, before it is shared.
#[component]
pub fn StreamSettingsMenuContent() -> Node {
    let (caps, mode) = (Caps::current(), stored_mode());
    let gaming = quality(StreamingMode::Gaming, (2, 30.0), caps);
    let screen = quality(StreamingMode::Screenshare, (2, 30.0), caps);
    let modes = [
        (
            StreamingMode::Gaming,
            tr!("Gaming"),
            tr!("Smooth {frameRate} FPS at up to {resolution}", frameRate = gaming.1, resolution = resolution_label(gaming.0.max(1))),
        ),
        (
            StreamingMode::Screenshare,
            tr!("Screen share"),
            tr!("Sharp text at up to {resolution}, {frameRate} FPS", resolution = resolution_label(screen.0.max(1)), frameRate = screen.1),
        ),
        (StreamingMode::Custom, tr!("Custom"), tr!("Dial in your own numbers")),
    ];
    let modes = modes.map(|(option, title, description)| jsx! {
        <MenuItemRadio key={option.name()} selected={mode == option}
            onSelect={move || if mode != option { voice_settings().update(&[("streamingMode", option.name().into())]) }}>
            <span className={styles::modeItem} data-flx="voice.stream-settings-menu-content.mode-item">
                <span className={styles::modeLabelColumn} data-flx="voice.stream-settings-menu-content.mode-label-column">
                    <span className={styles::modeTitle} data-flx="voice.stream-settings-menu-content.mode-title">{title}</span>
                    <span className={styles::modeDescription} data-flx="voice.stream-settings-menu-content.mode-description">{description}</span>
                </span>
            </span>
        </MenuItemRadio>
    });
    jsx! {
        <>
            <MenuGroup>
                <MenuGroupLabel data-flx="voice.stream-settings-menu-content.menu-group-label.streaming-mode">{tr!("Streaming mode")}</MenuGroupLabel>
                {modes.into_iter().collect::<Vec<_>>()}
            </MenuGroup>
            {(mode == StreamingMode::Custom).then(|| jsx! {
                <MenuGroup>
                    <SubMenu label={tr!("Resolution")} render={resolutions} />
                    <SubMenu label={tr!("Frame rate")} render={frame_rates} />
                </MenuGroup>
            })}
            <MenuGroup>
                <CheckboxItem checked={voice_settings().hide_stream_preview()}
                    onCheckedChange={|on: bool| voice_settings().update(&[("hideStreamPreview", on.into())])}>
                    {tr!("Hide preview thumbnail")}
                </CheckboxItem>
            </MenuGroup>
        </>
    }
}

/// While the screen is shared. `tail` stands below.
#[component]
pub fn ActiveScreenShareMenu(on_close: Callback, icon_class_name: &'static str, tail: Node) -> Node {
    let stop = with!((on_close) move || {
        on_close.run();
        view::spawn(async {
            if let Err(error) = stop_screen_share(true, true).await {
                LOGGER.error(format!("Failed to stop active screen share: {error}"));
            }
        });
    });
    let change = move || {
        on_close.run();
        share_picker::open(PickerMode::Switch);
    };
    jsx! {
        <>
            <MenuGroup>
                <MenuItem danger={true} onClick={stop} icon={jsx! {
                    <StopCircleIcon weight={Weight::Bold} className={icon_class_name} data-flx="voice.active-screen-share-menu.stop-circle-icon" />
                }}>
                    {tr!("Stop streaming")}
                </MenuItem>
                <MenuItem onClick={change} icon={jsx! {
                    <MonitorPlayIcon weight={Weight::Bold} className={icon_class_name} data-flx="voice.active-screen-share-menu.monitor-play-icon" />
                }}>
                    {tr!("Change stream")}
                </MenuItem>
            </MenuGroup>
            {tail}
        </>
    }
}

/// Of the caret beside the button for sharing.
#[component]
pub fn ScreenShareMenu(on_close: Callback) -> Node {
    let settings = jsx! {
        <MenuGroup>
            <MenuItem onClick={with!((on_close) move || open_voice_video_settings(&on_close, Some("video")))} icon={jsx! {
                <GearIcon weight={Weight::Fill} className={control_bar::icon} data-flx="voice.voice-control-bar.render-screen-share-menu.gear-icon" />
            }}>
                {tr!("Screen share settings")}
            </MenuItem>
        </MenuGroup>
    };
    if relay_call_state().sharing() {
        return jsx! { <ActiveScreenShareMenu onClose={on_close} iconClassName={control_bar::icon} tail={settings} /> };
    }
    jsx! { <><StreamSettingsMenuContent />{settings}</> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_sends_no_more_than_the_account_may() {
        assert_eq!(quality(StreamingMode::Gaming, (2, 30.0), BASE_CAPS), (2, 30.0));
        assert_eq!(quality(StreamingMode::Gaming, (2, 30.0), FULL_CAPS), (4, 60.0));
        assert_eq!(quality(StreamingMode::Screenshare, (2, 30.0), FULL_CAPS), (3, 30.0));
        assert_eq!(quality(StreamingMode::Custom, (5, 45.0), FULL_CAPS), (5, 30.0));
        assert_eq!(quality(StreamingMode::Custom, (1, 15.0), BASE_CAPS), (1, 15.0));
    }
}
