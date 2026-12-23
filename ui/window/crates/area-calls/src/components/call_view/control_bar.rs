// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/voice/components/{VoiceControlBar.tsx, VoiceControlBarStateMachine.ts}, without stages and phones

use crate::awaiting::{open_control_menu, open_screen_share_picker, preload_screen_share_sources, ControlMenu};
use crate::commands::voice_state_commands;
use crate::components::local_participant_controls::{is_camera_user_cap_blocked, may_stream, VOICE_CHANNEL_CAMERA_USER_LIMIT};
use crate::engine::connection::{connection, DisconnectReason};
use crate::engine::local_audio::{effective_audio, mute_reason};
use crate::engine::media_engine::media_engine;
use crate::engine::own_media::{set_camera_enabled, stop_screen_share};
use crate::engine::stream_watch::{get_stream_key_for_participant_identity, stream_watch};
use crate::relay::call_state::relay_call_state;
use crate::state::voice_call_layout::{voice_call_layout, PinnedSource};
use crate::texts::{voice_deafened_by_moderators_status_label, voice_no_speak_permission_label};
use base::tr;
use css::VoiceControlBar as styles;
use host::log::Logger;
use icons::{
    CaretDownIcon, DotsThreeIcon, EyeSlashIcon, Icon, IconRef, MicrophoneIcon, MicrophoneSlashIcon, MonitorArrowUpIcon, PhoneXIcon, SpeakerHighIcon,
    SpeakerSlashIcon, VideoCameraIcon, VideoCameraSlashIcon, Weight,
};
use ::state::input::keybind_commands::KeybindCommand;
use ::state::input::push_to_talk_hint::get_push_to_talk_hold_label;
use ::state::notification::sound_commands::play_sound;
use ::state::notification::sound_utils::SoundType;
use ::state::slots::MuteReason;
use ::state::{input_keybind, local_voice_state, voice_states};
use ui::keybind_hint::TooltipWithKeybind;
use ui_base::focus_ring::FocusRing;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

const LOGGER: Logger = Logger::new("VoiceControlBar");

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Signals {
    is_deafened: bool,
    is_guild_muted: bool,
    is_guild_deafened: bool,
    is_permission_muted: bool,
    is_push_to_talk: bool,
    is_self_muted: bool,
    effective_muted: bool,
    can_stream: bool,
    camera_on: bool,
    is_camera_limit_reached: bool,
    is_camera_cap_reached: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MuteLabel {
    ModeratorDeafened,
    ModeratorMuted,
    PermissionMuted,
    PushToTalkHint,
    Unmute,
    Mute,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CameraLabel {
    NoPermission,
    LimitReached,
    CapReached,
    TurnOff,
    TurnOn,
}
impl Signals {
    fn is_mic_locked(self) -> bool {
        self.is_guild_muted || self.is_guild_deafened || self.is_permission_muted
    }
    fn is_mute_pressed(self) -> bool {
        if self.is_push_to_talk { self.is_mic_locked() || self.is_self_muted } else { self.effective_muted }
    }
    fn mute_label(self) -> MuteLabel {
        if self.is_guild_deafened {
            MuteLabel::ModeratorDeafened
        } else if self.is_guild_muted {
            MuteLabel::ModeratorMuted
        } else if self.is_permission_muted {
            MuteLabel::PermissionMuted
        } else if self.is_push_to_talk && !self.is_self_muted {
            MuteLabel::PushToTalkHint
        } else if self.effective_muted {
            MuteLabel::Unmute
        } else {
            MuteLabel::Mute
        }
    }
    fn camera_label(self) -> CameraLabel {
        if !self.can_stream && !self.camera_on {
            CameraLabel::NoPermission
        } else if self.is_camera_limit_reached {
            CameraLabel::LimitReached
        } else if self.is_camera_cap_reached && !self.camera_on {
            CameraLabel::CapReached
        } else if self.camera_on {
            CameraLabel::TurnOff
        } else {
            CameraLabel::TurnOn
        }
    }
}

fn pressed(is_pressed: bool) -> &'static str {
    if is_pressed { "true" } else { "false" }
}

/// A button's words with its keys.
fn with_keys(label: Str, action: Option<KeybindCommand>) -> impl Fn() -> Node + 'static {
    move || {
        let combo = action.map(|action| input_keybind().get_by_action(action).combo);
        jsx! { <TooltipWithKeybind label={label.clone()} combo={combo} /> }
    }
}

/// The small arrow beside a button.
fn caret(label: Str, disabled: bool, menu: ControlMenu, on_near: Option<Callback>, flx: &'static str) -> Node {
    let near = with!((on_near) move || {
        if let Some(on_near) = &on_near {
            on_near.run();
        }
    });
    let on_focus = with!((near) move |_: FocusEvent| near());
    let which = match menu {
        ControlMenu::Output => ".output-settings",
        ControlMenu::Camera => "--2",
        ControlMenu::ScreenShare => ".screen-share-settings",
        ControlMenu::Input | ControlMenu::MoreOptions => "",
    };
    jsx! {
        <Tooltip text={&label}>
            <FocusRing offset={-2}>
                <button type="button" className={styles::settingsButton} onClick={move |e: MouseEvent| open_control_menu(&e, menu, true)}
                    onFocus={on_focus} onPointerEnter={move |_: PointerEvent| near()}
                    disabled={disabled} aria-label={&label} aria-haspopup="menu" data-flx={flx}>
                    <CaretDownIcon weight={Weight::Bold} className={styles::iconSmall}
                        data-flx={format!("voice.voice-control-bar.voice-control-bar-inner.icon-small{which}")} />
                </button>
            </FocusRing>
        </Tooltip>
    }
}

fn icon(icon: IconRef, weight: Weight, which: &'static str) -> Node {
    let flx = format!("voice.voice-control-bar.voice-control-bar-inner.icon{which}");
    jsx! { <Icon icon={icon} weight={weight} className={styles::icon} data-flx={flx} /> }
}

fn toggle_camera(is_on: bool, is_connected: bool) {
    if !is_connected {
        return;
    }
    view::spawn(async move {
        // Rust opens the camera chosen in Relay's settings; there is no picture of it before.
        if let Err(error) = set_camera_enabled(!is_on, None, true).await {
            LOGGER.error(format!("Failed to toggle camera: {error}"));
        }
    });
}
fn toggle_screen_share(is_sharing: bool, is_connected: bool) {
    if !is_connected {
        return;
    }
    if !is_sharing {
        open_screen_share_picker();
        return;
    }
    view::spawn(async {
        if let Err(error) = stop_screen_share(true, true).await {
            LOGGER.error(format!("Failed to toggle screen share: {error}"));
        }
    });
}

/// Ends watching the shared screen that is shown large.
#[component]
fn StopWatchingButton() -> Node {
    let call = connection().state();
    let layout = voice_call_layout();
    let identity = layout.pinned_participant_identity().filter(|_| layout.pinned_participant_source() == Some(PinnedSource::ScreenShare));
    let key = identity.and_then(|identity| get_stream_key_for_participant_identity(call.guild, call.channel, &identity));
    let is_own = |key: &Str| call.connection.as_ref().is_some_and(|own| key.ends_with(&format!(":{own}")));
    let Some(key) = key.filter(|key| stream_watch().is_watched(key) && !is_own(key)) else { return Node::Empty };
    let label = tr!("Stop watching stream");
    jsx! {
        <Tooltip text={&label}>
            <FocusRing offset={-2}>
                <button type="button" className={styles::stopWatchingButton} aria-label={&label}
                    onClick={move |_: MouseEvent| {
                        if stream_watch().stop(&key, call.guild, call.channel) {
                            play_sound(SoundType::ViewerLeave, false);
                        }
                    }}
                    data-flx="voice.voice-control-bar.voice-control-bar-inner.stop-watching-button">
                    {icon(EyeSlashIcon::ICON, Weight::Fill, "")}
                </button>
            </FocusRing>
        </Tooltip>
    }
}

/// The buttons at the lower edge of a call.
#[component]
pub fn VoiceControlBar() -> Node {
    let call = connection().state();
    let relay = relay_call_state();
    if !call.connected {
        return Node::Empty;
    }
    let state = call.connection.as_ref().and_then(|id| voice_states().get_voice_state_by_connection_id(id));
    let (camera_on, sharing) = (relay.camera(), relay.sharing());
    let audio = effective_audio();
    let reason = mute_reason();
    let is_permission_muted = reason == Some(MuteReason::Permission);
    let people = call.channel.map_or(0, |channel| voice_states().get_all_voice_states_in_channel(call.guild, channel).len());
    let signals = Signals {
        is_deafened: local_voice_state().get_self_deaf(),
        is_guild_muted: state.as_ref().is_some_and(|state| state.mute.or(false)),
        is_guild_deafened: state.as_ref().is_some_and(|state| state.deaf.or(false)),
        is_permission_muted,
        is_push_to_talk: input_keybind().is_push_to_talk_effective(),
        is_self_muted: audio.mute || reason == Some(MuteReason::SelfMuted),
        effective_muted: audio.mute || reason.is_some(),
        can_stream: may_stream(call.guild, call.channel),
        camera_on,
        is_camera_limit_reached: !camera_on && people > VOICE_CHANNEL_CAMERA_USER_LIMIT as usize,
        is_camera_cap_reached: is_camera_user_cap_blocked(camera_on),
    };
    let mute_label = match signals.mute_label() {
        MuteLabel::ModeratorDeafened => voice_deafened_by_moderators_status_label(true),
        MuteLabel::ModeratorMuted => tr!("Muted by moderators"),
        MuteLabel::PermissionMuted => voice_no_speak_permission_label(true),
        MuteLabel::PushToTalkHint => {
            get_push_to_talk_hold_label(|key| tr!("Push-to-talk is on. Hold {pushToTalkHint} to speak.", pushToTalkHint = key))
        }
        MuteLabel::Unmute => tr!("Unmute"),
        MuteLabel::Mute => tr!("Mute"),
    };
    let deafen_label = match (signals.is_guild_deafened, signals.is_deafened) {
        (true, _) => voice_deafened_by_moderators_status_label(true),
        (_, true) => tr!("Undeafen"),
        _ => tr!("Deafen"),
    };
    let camera_kind = signals.camera_label();
    let limit = VOICE_CHANNEL_CAMERA_USER_LIMIT;
    let camera_label = match camera_kind {
        CameraLabel::NoPermission => tr!("You can't turn on your camera in this channel"),
        CameraLabel::LimitReached => {
            tr!("Cameras are off above {voiceChannelCameraUserLimit} participants", voiceChannelCameraUserLimit = limit)
        }
        CameraLabel::CapReached => tr!(
            "This channel is at its camera limit. Up to {voiceChannelCameraUserLimit} people can share video in it.",
            voiceChannelCameraUserLimit = limit
        ),
        CameraLabel::TurnOff => tr!("Turn off camera"),
        CameraLabel::TurnOn => tr!("Turn on camera"),
    };
    let is_camera_disabled = !matches!(camera_kind, CameraLabel::TurnOff | CameraLabel::TurnOn);
    let is_share_disabled = !signals.can_stream && !sharing;
    let share_label = match (is_share_disabled, sharing) {
        (true, _) => tr!("You can't share your screen in this channel"),
        (_, true) => tr!("End screen share"),
        _ => tr!("Share your screen"),
    };
    let is_mic_locked = signals.is_mic_locked();
    let is_mute_pressed = signals.is_mute_pressed();
    let is_deafen_pressed = signals.is_deafened || signals.is_guild_deafened;
    let near_share = (!is_share_disabled).then(|| Callback::new(move |()| {
        if !sharing {
            preload_screen_share_sources();
        }
    }));
    let near = with!((near_share) move || {
        if let Some(near) = &near_share {
            near.run();
        }
    });
    let near_by_focus = with!((near) move |_: FocusEvent| near());
    let more_label = tr!("More options");
    let disconnect_label = tr!("Disconnect");
    let menu_at_pointer = |menu: ControlMenu| Callback::new(move |e: MouseEvent| open_control_menu(&e, menu, false));
    jsx! {
        <div className={styles::container} data-voice-call-control-bar="true" data-flx="voice.voice-control-bar.voice-control-bar-inner.container">
            <div className={styles::buttonContainer} data-flx="voice.voice-control-bar.voice-control-bar-inner.button-container">
                <Tooltip text={with_keys(mute_label.clone(), (!is_mic_locked).then_some(KeybindCommand::VoiceToggleMute))}>
                    <FocusRing offset={-2}>
                        <div data-flx="voice.voice-control-bar.voice-control-bar-inner.div">
                            <button type="button"
                                className={cx![
                                    styles::button, if is_mute_pressed { styles::buttonMuted } else { styles::buttonUnmuted },
                                    is_mic_locked.then_some("disabled"),
                                ]}
                                onClick={(!is_mic_locked).then(|| Callback::new(|_: MouseEvent| voice_state_commands::toggle_self_mute()))}
                                onContextMenu={menu_at_pointer(ControlMenu::Input)} disabled={is_mic_locked} aria-label={mute_label}
                                aria-pressed={pressed(is_mute_pressed)} data-flx="voice.voice-control-bar.voice-control-bar-inner.button.undefined">
                                {icon(if is_mute_pressed { MicrophoneSlashIcon::ICON } else { MicrophoneIcon::ICON }, Weight::Fill, if is_mute_pressed { "" } else { "--2" })}
                            </button>
                        </div>
                    </FocusRing>
                </Tooltip>
                {caret(tr!("Input settings"), false, ControlMenu::Input, None,
                    "voice.voice-control-bar.voice-control-bar-inner.settings-button.input-settings-click")}
            </div>
            <div className={styles::buttonContainer} data-flx="voice.voice-control-bar.voice-control-bar-inner.button-container.output-settings">
                <Tooltip text={with_keys(deafen_label.clone(), (!signals.is_guild_deafened).then_some(KeybindCommand::VoiceToggleDeafen))}>
                    <FocusRing offset={-2}>
                        <div data-flx="voice.voice-control-bar.voice-control-bar-inner.div--2">
                            <button type="button"
                                className={cx![
                                    styles::button, if is_deafen_pressed { styles::buttonDeafened } else { styles::buttonUnmuted },
                                    signals.is_guild_deafened.then_some("disabled"),
                                ]}
                                onClick={(!signals.is_guild_deafened)
                                    .then(|| Callback::new(|_: MouseEvent| voice_state_commands::toggle_self_deaf()))}
                                onContextMenu={menu_at_pointer(ControlMenu::Output)} disabled={signals.is_guild_deafened}
                                aria-label={deafen_label} aria-pressed={pressed(is_deafen_pressed)}
                                data-flx="voice.voice-control-bar.voice-control-bar-inner.button.undefined--2">
                                {icon(if is_deafen_pressed { SpeakerSlashIcon::ICON } else { SpeakerHighIcon::ICON }, Weight::Fill, if is_deafen_pressed { "--3" } else { "--4" })}
                            </button>
                        </div>
                    </FocusRing>
                </Tooltip>
                {caret(tr!("Output settings"), false, ControlMenu::Output, None,
                    "voice.voice-control-bar.voice-control-bar-inner.settings-button.output-settings-click")}
            </div>
            <div className={styles::buttonContainer} data-flx="voice.voice-control-bar.voice-control-bar-inner.button-container--2">
                <Tooltip text={&camera_label}>
                    <FocusRing offset={-2}>
                        <button type="button"
                            className={cx![styles::button, if camera_on { styles::buttonCameraOn } else { styles::buttonCameraOff }]}
                            onClick={(!is_camera_disabled)
                                .then(|| Callback::new(move |_: MouseEvent| toggle_camera(camera_on, connection().connected())))}
                            onContextMenu={(!is_camera_disabled).then(|| menu_at_pointer(ControlMenu::Camera))}
                            disabled={is_camera_disabled} aria-label={&camera_label} aria-pressed={pressed(camera_on)}
                            data-flx="voice.voice-control-bar.voice-control-bar-inner.button.undefined--3">
                            {icon(if camera_on { VideoCameraIcon::ICON } else { VideoCameraSlashIcon::ICON }, Weight::Fill, if camera_on { "--5" } else { "--6" })}
                        </button>
                    </FocusRing>
                </Tooltip>
                {caret(tr!("Camera settings"), false, ControlMenu::Camera, None,
                    "voice.voice-control-bar.voice-control-bar-inner.settings-button.camera-settings-click")}
            </div>
            <div className={styles::buttonContainer}
                data-flx="voice.voice-control-bar.voice-control-bar-inner.button-container.screen-share-settings">
                <Tooltip text={&share_label}>
                    <FocusRing offset={-2}>
                        <button type="button"
                            className={cx![styles::button, if sharing { styles::buttonScreenShareOn } else { styles::buttonScreenShareOff }]}
                            onClick={(!is_share_disabled)
                                .then(|| Callback::new(move |_: MouseEvent| toggle_screen_share(sharing, connection().connected())))}
                            onContextMenu={(!is_share_disabled).then(|| menu_at_pointer(ControlMenu::ScreenShare))}
                            onFocus={near_by_focus} onPointerEnter={move |_: PointerEvent| near()}
                            disabled={is_share_disabled} aria-label={&share_label} aria-pressed={pressed(sharing)}
                            data-flx="voice.voice-control-bar.voice-control-bar-inner.button.undefined--4">
                            {icon(MonitorArrowUpIcon::ICON, Weight::Bold, "--7")}
                        </button>
                    </FocusRing>
                </Tooltip>
                {caret(tr!("Screen share settings"), is_share_disabled, ControlMenu::ScreenShare, near_share,
                    "voice.voice-control-bar.voice-control-bar-inner.settings-button.screen-share-settings-click")}
            </div>
            <Tooltip text={&more_label}>
                <FocusRing offset={-2}>
                    <button type="button" className={cx![styles::button, styles::buttonMoreOptions]}
                        onClick={|e: MouseEvent| open_control_menu(&e, ControlMenu::MoreOptions, true)} aria-label={&more_label}
                        aria-haspopup="menu" data-flx="voice.voice-control-bar.voice-control-bar-inner.button.more-options-click">
                        {icon(DotsThreeIcon::ICON, Weight::Bold, "--8")}
                    </button>
                </FocusRing>
            </Tooltip>
            <span className={styles::buttonSeparator} aria-hidden="true"
                data-flx="voice.voice-control-bar.voice-control-bar-inner.button-separator" />
            <Tooltip text={&disconnect_label}>
                <FocusRing offset={-2}>
                    <button type="button" className={cx![styles::button, styles::buttonDisconnect]}
                        onClick={|_: MouseEvent| media_engine().disconnect_from_voice_channel(DisconnectReason::User)}
                        aria-label={&disconnect_label} data-flx="voice.voice-control-bar.voice-control-bar-inner.button.disconnect">
                        {icon(PhoneXIcon::ICON, Weight::Fill, "--9")}
                    </button>
                </FocusRing>
            </Tooltip>
            <StopWatchingButton />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_buttons_say() {
        let open = Signals { can_stream: true, ..Default::default() };
        assert_eq!((open.mute_label(), open.is_mute_pressed()), (MuteLabel::Mute, false));
        let key = Signals { is_push_to_talk: true, effective_muted: true, ..open };
        assert_eq!((key.mute_label(), key.is_mute_pressed()), (MuteLabel::PushToTalkHint, false));
        let locked = Signals { is_guild_muted: true, ..key };
        assert_eq!((locked.mute_label(), locked.is_mute_pressed()), (MuteLabel::ModeratorMuted, true));
        assert_eq!(Signals::default().camera_label(), CameraLabel::NoPermission);
        assert_eq!(Signals { is_camera_cap_reached: true, ..open }.camera_label(), CameraLabel::CapReached);
        assert_eq!(Signals { is_camera_cap_reached: true, camera_on: true, ..open }.camera_label(), CameraLabel::TurnOff);
    }
}
