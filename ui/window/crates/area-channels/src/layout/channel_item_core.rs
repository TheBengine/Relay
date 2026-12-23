// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/layout/ChannelItem.tsx, `ChannelItemCore`

use crate::channel::channel_icon::channel_icon;
use base::constants::channel_constants::channel_types::GUILD_TEXT;
use css::ChannelItem as styles;
use state::slots::ChannelIcon;
use ui::utils::use_element_overflow::{use_element_overflow, OverflowAxis};
use ui::Tooltip;
use view::prelude::*;

/// The row of a text channel that is not there, always as if the pointer were on it.
#[component]
pub fn ChannelItemCore(name: Str, typing_indicator: Node, class_name: Str) -> Node {
    let label = use_state(|| None::<web::Element>);
    let label_ref = use_callback((), move |node: Option<web::Element>| label.set(node));
    let is_overflowing = use_element_overflow(label.get(), OverflowAxis::Horizontal);
    let icon = channel_icon(ChannelIcon {
        channel: None,
        kind: GUILD_TEXT,
        class_name: cx![styles::channelItemIcon, styles::channelItemIconUnselected],
        data_flx: "app.channel-item.channel-item-core.channel-item-icon".into(),
        size: None,
    });
    jsx! {
        <div className={cx![styles::channelItemCore, styles::channelItemCoreUnselected, styles::channelItemCoreHovered, class_name]}
            data-flx="app.channel-item.channel-item-core.channel-item-core">
            <Tooltip text={name.clone()}><div aria-hidden="true" data-flx="app.channel-item.channel-item-core.div">{icon}</div></Tooltip>
            <Tooltip text={if is_overflowing { name.clone() } else { Str::default() }}>
                <span ref={label_ref} className={styles::channelItemLabel} data-flx="app.channel-item.channel-item-core.channel-item-label">{name}</span>
            </Tooltip>
            <div className={styles::channelItemActions} data-flx="app.channel-item.channel-item-core.channel-item-actions">{typing_indicator}</div>
        </div>
    }
}
