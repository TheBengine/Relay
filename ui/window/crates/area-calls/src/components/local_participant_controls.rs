// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/voice_connection_status/{LocalParticipantControls.tsx,
// LocalParticipantControlsStateMachine.ts} and voice/hooks/useCameraUserCapBlocked.ts

use crate::control_menus;
use crate::engine::connection::connection;
use crate::engine::own_media::set_camera_enabled;
use crate::relay::call_state::relay_call_state;
use base::{tr, Id, Permissions};
use css::VoiceConnectionStatus as styles;
use host::log::Logger;
use icons::{CameraIcon, CameraSlashIcon, MonitorPlayIcon, Weight};
use std::collections::HashSet;
use ::state::permissions::permission::On;
use ::state::{permission, users, voice_states};
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

/// `@fluxer/constants/src/LimitConstants`
pub const VOICE_CHANNEL_CAMERA_USER_LIMIT: u32 = 25;
const LOGGER: Logger = Logger::new("VoiceConnectionStatus");

/// Whether the camera or the screen of this window can be shared now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaControl {
    Waiting,
    PermissionBlocked,
    CapBlocked,
    Active,
    Ready,
}
impl MediaControl {
    pub fn new(is_connected: bool, can_stream: bool, is_enabled: bool, is_cap_reached: bool) -> Self {
        if !is_connected {
            Self::Waiting
        } else if !can_stream && !is_enabled {
            Self::PermissionBlocked
        } else if is_cap_reached && !is_enabled {
            Self::CapBlocked
        } else if is_enabled {
            Self::Active
        } else {
            Self::Ready
        }
    }
    pub fn is_disabled(self) -> bool {
        !matches!(self, Self::Active | Self::Ready)
    }
}

/// Do as many people as may be show their camera already?
pub fn is_camera_user_cap_blocked(is_own_camera_enabled: bool) -> bool {
    let call = connection().state();
    let Some(channel) = call.channel.filter(|_| !is_own_camera_enabled) else { return false };
    let me = users().current_user_id();
    let states = voice_states().get_all_voice_states_in_channel(call.guild, channel);
    let with_camera: HashSet<Id> =
        states.iter().filter(|state| state.self_video.or(false) && Some(state.user_id) != me).map(|state| state.user_id).collect();
    with_camera.len() >= VOICE_CHANNEL_CAMERA_USER_LIMIT as usize
}

pub fn may_stream(guild: Option<Id>, channel: Option<Id>) -> bool {
    guild.is_none() || channel.is_none_or(|channel| permission().can(Permissions::STREAM, On::Channel(channel)))
}

/// The camera button and the button for sharing the screen in the connection panel.
#[component]
pub fn LocalParticipantControls() -> Node {
    let call = connection().state();
    let relay = relay_call_state();
    let (camera_on, sharing) = (call.connected && relay.camera(), call.connected && relay.sharing());
    let can_stream = may_stream(call.guild, call.channel);
    let camera = MediaControl::new(call.connected, can_stream, camera_on, is_camera_user_cap_blocked(camera_on));
    let screen = MediaControl::new(call.connected, can_stream, sharing, false);
    let camera_label = match camera {
        MediaControl::Waiting => tr!("Waiting for connection…"),
        MediaControl::PermissionBlocked => tr!("You can't turn on your camera in this channel"),
        MediaControl::CapBlocked => tr!(
            "This channel is at its camera limit. Up to {voiceChannelCameraUserLimit} people can share video in it.",
            voiceChannelCameraUserLimit = VOICE_CHANNEL_CAMERA_USER_LIMIT
        ),
        MediaControl::Active => tr!("Turn off camera"),
        MediaControl::Ready => tr!("Turn on camera"),
    };
    let screen_label = match screen {
        MediaControl::Waiting => tr!("Waiting for connection…"),
        MediaControl::PermissionBlocked => tr!("You can't share your screen in this channel"),
        MediaControl::Active => tr!("Configure or end screen share"),
        MediaControl::CapBlocked | MediaControl::Ready => tr!("Share your screen"),
    };
    let toggle_camera = Callback::new(move |_: MouseEvent| {
        view::spawn(async move {
            // Rust opens the camera chosen in Relay's settings; there is no picture of it before.
            if let Err(error) = set_camera_enabled(!camera_on, None, true).await {
                LOGGER.error(format!("Failed to toggle camera: {error}"));
            }
        });
    });
    let screen_click = Callback::new(move |e: MouseEvent| match screen {
        MediaControl::Active => control_menus::open_active_screen_share_menu(&e, styles::icon),
        MediaControl::Ready => control_menus::open_screen_share_picker(),
        _ => {}
    });
    let screen_menu = Callback::new(|e: MouseEvent| control_menus::open_active_screen_share_menu(&e, styles::icon));
    jsx! {
        <Tooltip text={&camera_label}>
            <FocusRing offset={-2} enabled={!camera.is_disabled()} data-flx="voice.voice-connection-status.local-participant-controls.focus-ring">
                <button type="button" className={cx![styles::mediaButton, camera_on.then_some(styles::cameraActive)]}
                    onClick={(!camera.is_disabled()).then_some(toggle_camera)}
                    onContextMenu={(!camera.is_disabled()).then(|| Callback::new(|e: MouseEvent| control_menus::open_camera_settings_menu(&e)))}
                    disabled={camera.is_disabled()} aria-disabled={camera.is_disabled().then_some("true")} aria-label={&camera_label}
                    aria-pressed={if camera_on { "true" } else { "false" }}
                    data-flx="voice.voice-connection-status.local-participant-controls.media-button.undefined">
                    {if camera_on {
                        jsx! { <CameraIcon weight={Weight::Fill} className={styles::mediaIcon}
                            data-flx="voice.voice-connection-status.local-participant-controls.media-icon" /> }
                    } else {
                        jsx! { <CameraSlashIcon weight={Weight::Fill} className={styles::mediaIcon}
                            data-flx="voice.voice-connection-status.local-participant-controls.media-icon--2" /> }
                    }}
                </button>
            </FocusRing>
        </Tooltip>
        <Tooltip text={&screen_label}>
            <FocusRing offset={-2} enabled={!screen.is_disabled()} data-flx="voice.voice-connection-status.local-participant-controls.focus-ring--2">
                <button type="button" className={cx![styles::mediaButton, sharing.then_some(styles::screenShareActive)]}
                    onClick={(!screen.is_disabled()).then_some(screen_click)}
                    onContextMenu={sharing.then_some(screen_menu)}
                    disabled={screen.is_disabled()} aria-disabled={screen.is_disabled().then_some("true")} aria-label={&screen_label}
                    aria-pressed={if sharing { "true" } else { "false" }}
                    data-flx="voice.voice-connection-status.local-participant-controls.media-button.undefined--2">
                    <MonitorPlayIcon weight={Weight::Bold} className={styles::mediaIcon}
                        data-flx="voice.voice-connection-status.local-participant-controls.media-icon--3" />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_may_be_shared() {
        assert_eq!(MediaControl::new(false, true, true, false), MediaControl::Waiting);
        assert_eq!(MediaControl::new(true, false, false, true), MediaControl::PermissionBlocked);
        assert_eq!(MediaControl::new(true, false, true, true), MediaControl::Active);
        assert_eq!(MediaControl::new(true, true, false, true), MediaControl::CapBlocked);
        assert_eq!(MediaControl::new(true, true, false, false), MediaControl::Ready);
    }
}
