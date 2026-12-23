// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelOriginIcon.tsx

//! A community's picture with the kind of channel in its corner.

use crate::guild_icon::GuildIcon;
use css::ChannelOriginIcon as styles;
use state::{guilds, slots, Channel};
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;

fn channel_icon(channel: &Channel, class_name: Str, data_flx: &'static str) -> Node {
    if !slots::CHANNEL_ICON.is_filled() {
        return Node::Empty;
    }
    slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: Some(channel.id),
        kind: channel.kind,
        class_name,
        data_flx: data_flx.into(),
        size: None,
    })
}

#[component]
pub fn ChannelBadgedIcon(channel: Rc<Channel>, children: Node, highlighted: bool, size: f64) -> Node {
    let icon = channel_icon(&channel, styles::badgeIcon.into(), "channel.channel-origin-icon.channel-badged-icon.badge-icon");
    jsx! {
        <div className={styles::frame} style={style! { "--origin-icon-size" => rem_from_px(size) }}
            data-flx="channel.channel-origin-icon.channel-badged-icon.frame">
            <div className={styles::cutout} data-flx="channel.channel-origin-icon.channel-badged-icon.cutout">{children}</div>
            <div className={cx![styles::badge, (highlighted, styles::badgeHighlighted)]}
                data-flx="channel.channel-origin-icon.channel-badged-icon.badge">
                {icon}
            </div>
        </div>
    }
}

/// Only the kind of channel where there is no community.
#[component]
pub fn ChannelOriginIcon(channel: Rc<Channel>, highlighted: bool, size: f64) -> Node {
    let Some(guild) = channel.guild_id.and_then(|id| guilds().get_guild(id)) else {
        let class_name = if highlighted {
            format!("{} {}", styles::fallbackIcon, styles::fallbackIconHighlighted).into()
        } else {
            styles::fallbackIcon.into()
        };
        return jsx! {
            <span className={styles::frame} style={style! { "--origin-icon-size" => rem_from_px(size) }}
                data-flx="channel.channel-origin-icon.frame">
                {channel_icon(&channel, class_name, "channel.channel-origin-icon.fallback-icon")}
            </span>
        };
    };
    jsx! {
        <ChannelBadgedIcon channel={channel} highlighted={highlighted} size={size}>
            <GuildIcon id={guild.id} name={&guild.name} icon={guild.icon.clone()} sizePx={size} />
        </ChannelBadgedIcon>
    }
}
