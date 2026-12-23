// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/sidebar_nav/VoiceBadge.tsx, without stages.

use crate::awaiting::rail_items::voice_channel_icon;
use css::GuildsLayout as guild_styles;
use icons::{MonitorPlayIcon, VideoCameraIcon};
use view::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VoiceBadgeActivity {
    #[default]
    Voice,
    Screenshare,
    Video,
}

fn voice_badge_icon(activity: VoiceBadgeActivity) -> Node {
    match activity {
        VoiceBadgeActivity::Screenshare => jsx! {
            <MonitorPlayIcon weight="bold" className={guild_styles::guildVoiceBadgeIcon}
                data-flx="app.sidebar-nav.voice-badge.get-voice-badge-icon.monitor-play-icon" />
        },
        VoiceBadgeActivity::Video => jsx! {
            <VideoCameraIcon weight="fill" className={guild_styles::guildVoiceBadgeIcon}
                data-flx="app.sidebar-nav.voice-badge.get-voice-badge-icon.video-camera-icon" />
        },
        VoiceBadgeActivity::Voice => voice_channel_icon(
            guild_styles::guildVoiceBadgeIcon,
            "app.sidebar-nav.voice-badge.get-voice-badge-icon.speaker-high-icon",
        ),
    }
}

#[component]
pub fn VoiceBadge(class_name: Option<Str>, #[default(VoiceBadgeActivity::Voice)] activity: VoiceBadgeActivity) -> Node {
    jsx! {
        <div className={cx![guild_styles::guildVoiceBadge, class_name]} data-flx="app.sidebar-nav.voice-badge.div">
            <div className={guild_styles::guildVoiceBadgeInner} data-flx="app.sidebar-nav.voice-badge.div--2">
                {voice_badge_icon(activity)}
            </div>
        </div>
    }
}
