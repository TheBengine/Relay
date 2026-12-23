// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/VoiceStateIcons.tsx

use crate::texts;
use base::tr;
use css::VoiceStateIcons as styles;
use icons::{MicrophoneSlashIcon, SpeakerSlashIcon, VideoCameraIcon, Weight};
use shared::live_badge::LiveBadge;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
pub fn VoiceStateIcons(
    is_self_muted: bool,
    is_self_deafened: bool,
    is_guild_muted: bool,
    is_guild_deafened: bool,
    is_permission_muted: bool,
    is_current_user: bool,
    is_camera_on: bool,
    is_screen_sharing: bool,
    class_name: Option<Str>,
) -> Node {
    let mute_label = if is_guild_muted {
        tr!("Muted by moderators")
    } else if is_permission_muted {
        texts::voice_no_speak_permission_label(is_current_user)
    } else {
        tr!("Muted")
    };
    let mute_class = if is_guild_muted || is_permission_muted { styles::iconGuildAction } else { styles::iconMuted };
    let deafen_label = if is_guild_deafened {
        texts::voice_deafened_by_moderators_status_label(is_current_user)
    } else {
        texts::voice_deafened_status_label(is_current_user)
    };
    let deafen_class = if is_guild_deafened { styles::iconGuildAction } else { styles::iconMuted };
    jsx! {
        <div className={cx![styles::container, class_name]} data-flx="app.voice-state-icons.container">
            {is_camera_on.then(|| jsx! {
                <Tooltip text={tr!("Camera on")}>
                    <VideoCameraIcon weight={Weight::Fill} className={cx![styles::icon, styles::iconMuted]} data-flx="app.voice-state-icons.icon" />
                </Tooltip>
            })}
            {(is_guild_muted || is_permission_muted || is_self_muted).then(|| jsx! {
                <Tooltip text={mute_label}>
                    <MicrophoneSlashIcon weight={Weight::Fill} className={cx![styles::icon, mute_class]} data-flx="app.voice-state-icons.icon--2" />
                </Tooltip>
            })}
            {(is_guild_deafened || is_self_deafened).then(|| jsx! {
                <Tooltip text={deafen_label}>
                    <SpeakerSlashIcon weight={Weight::Fill} className={cx![styles::icon, deafen_class]} data-flx="app.voice-state-icons.icon--3" />
                </Tooltip>
            })}
            {is_screen_sharing.then(|| jsx! { <LiveBadge /> })}
        </div>
    }
}
