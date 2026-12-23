// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelOriginIcon.tsx

use super::channel_icon;
use css::ChannelOriginIcon as styles;
use state::Channel;
use std::rc::Rc;
use ui_base::theme::rem_from_px;
use view::prelude::*;

/// The picture of something with the sign of the channel on its corner.
#[component]
pub fn ChannelBadgedIcon(channel: Rc<Channel>, children: Node, highlighted: bool, size: f64) -> Node {
    jsx! {
        <div className={styles::frame} style={style! { "--origin-icon-size" => rem_from_px(size) }}
            data-flx="channel.channel-origin-icon.channel-badged-icon.frame">
            <div className={styles::cutout} data-flx="channel.channel-origin-icon.channel-badged-icon.cutout">{children}</div>
            <div className={cx![styles::badge, (highlighted, styles::badgeHighlighted)]} data-flx="channel.channel-origin-icon.channel-badged-icon.badge">
                {channel_icon(&channel, styles::badgeIcon, "channel.channel-origin-icon.channel-badged-icon.badge-icon")}
            </div>
        </div>
    }
}
