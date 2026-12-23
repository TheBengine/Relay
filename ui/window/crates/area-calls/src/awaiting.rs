// SPDX-License-Identifier: AGPL-3.0-or-later

//! What package P15 (call menus, screen sharing) draws and the call view asks for.

use crate::components::screen_share_menus::{ActiveScreenShareMenu, ScreenShareMenu};
use crate::components::voice_settings_menus::{VoiceCameraSettingsMenu, VoiceDeviceSettingsMenu, VoiceMoreOptionsMenu};
use crate::relay::share_picker::{self, PickerMode};
use crate::state::voice_settings::DeviceSetting;
use base::{Id, Str};
use ::state::slots::{self, UserPopout};
use ::state::User;
use std::rc::Rc;
use ui::commands::context_menu_commands;
use view::prelude::*;

/// Where a menu about somebody in a call was opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuSurface {
    ParticipantList,
    CallTile,
    CallAvatar,
    ParticipantAvatarList,
}

/// What the menu is about.
#[derive(Clone, PartialEq)]
pub enum MenuSource {
    Participant,
    /// Of a person whose camera or shared screen comes to the front on "Focus".
    ParticipantWithCamera,
    ParticipantWithScreenShare,
    Camera,
    OwnScreenShare,
    UnwatchedScreenShare { on_watch: Callback },
    WatchedScreenShare { has_audio: bool, on_stop_watching: Callback },
}

/// Several connections of one person in one tile.
#[derive(Clone)]
pub struct DeviceGroup {
    pub hidden_connection_count: usize,
    pub device_connection_count: usize,
    pub is_expanded: bool,
    pub on_toggle: Callback,
}

/// `VoiceParticipantContextMenu`
#[derive(Clone)]
pub struct VoiceParticipantMenu {
    pub user: Rc<User>,
    pub participant_name: Str,
    pub guild: Option<Id>,
    pub channel: Option<Id>,
    pub connection: Option<Str>,
    pub surface: MenuSurface,
    pub source: MenuSource,
    pub is_grouped_item: bool,
    pub is_parent_grouped_item: bool,
    pub group_contains_local_connection: bool,
    pub device_group: Option<DeviceGroup>,
}

pub fn open_voice_participant_menu(event: &MouseEvent, menu: VoiceParticipantMenu) {
    event.prevent_default();
    event.stop_propagation();
    let _ = menu;
}

/// `StreamWatchHoverPopout`: a small picture of the shared screen beside its only child.
pub fn with_stream_watch_hover(enabled: bool, stream_key: Str, guild: Option<Id>, channel: Option<Id>, child: Node) -> Node {
    let _ = (enabled, stream_key, guild, channel);
    child
}

/// `PreloadableUserPopout`: a click on the child opens the person's card. `on_change` hears whether it is open.
pub fn with_user_popout(user: Id, guild: Option<Id>, position: &'static str, on_change: Option<Callback<bool>>, child: Node) -> Node {
    let popout = UserPopout { position, ..UserPopout::new(user, guild, child) };
    match on_change {
        Some(on_change) if slots::USER_POPOUT_FOLLOWED.is_filled() => slots::USER_POPOUT_FOLLOWED.call((popout, on_change)),
        _ if slots::USER_POPOUT.is_filled() => slots::USER_POPOUT.call(popout),
        _ => popout.child,
    }
}

/// `openRelaySharePicker`
pub fn open_screen_share_picker() {
    share_picker::open(PickerMode::Start);
}

/// `ActiveScreenShareMenu`
pub fn open_active_screen_share_menu(event: &MouseEvent, icon_class_name: &'static str) {
    event.prevent_default();
    event.stop_propagation();
    let menu = move |on_close: Callback| jsx! { <ActiveScreenShareMenu onClose={on_close} iconClassName={icon_class_name} /> };
    context_menu_commands::open_from_event(event, menu, Default::default());
}

/// `VoiceCameraSettingsMenu`
pub fn open_camera_settings_menu(event: &MouseEvent) {
    open_control_menu(event, ControlMenu::Camera, false);
}

/// Which menu a caret of the control bar opens. `anchored`: above the button, otherwise at the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ControlMenu {
    Input,
    Output,
    Camera,
    ScreenShare,
    MoreOptions,
}
/// `VoiceSettingsMenus`
pub fn open_control_menu(event: &MouseEvent, menu: ControlMenu, anchored: bool) {
    event.prevent_default();
    event.stop_propagation();
    let render = move |on_close: Callback| match menu {
        ControlMenu::Input => jsx! { <VoiceDeviceSettingsMenu which={DeviceSetting::Input} onClose={on_close} /> },
        ControlMenu::Output => jsx! { <VoiceDeviceSettingsMenu which={DeviceSetting::Output} onClose={on_close} /> },
        ControlMenu::Camera => jsx! { <VoiceCameraSettingsMenu onClose={on_close} /> },
        ControlMenu::ScreenShare => jsx! { <ScreenShareMenu onClose={on_close} /> },
        ControlMenu::MoreOptions => jsx! { <VoiceMoreOptionsMenu onClose={on_close} /> },
    };
    if anchored {
        context_menu_commands::open_above_element_bottom_left(event, render, None, Default::default());
    } else {
        context_menu_commands::open_from_event(event, render, Default::default());
    }
}

/// `useStreamPreview`: the last small picture of a screen nobody here watches.
pub fn stream_preview(enabled: bool, stream_key: &Str, guild: Option<Id>, channel: Option<Id>) -> Option<Str> {
    let _ = (enabled, stream_key, guild, channel);
    None
}

/// `StreamSpectatorsPopout`
pub fn with_spectators_popout(
    viewers: &[Rc<User>],
    guild: Option<Id>,
    channel: Option<Id>,
    on_open_change: Option<Callback<bool>>,
    child: Node,
) -> Node {
    let _ = (viewers, guild, channel, on_open_change);
    child
}

/// `preloadScreenSharePickerSources`
pub fn preload_screen_share_sources() {}
