// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelPageHeaderTitle.tsx

use css::ChannelPageHeaderTitle as styles;
use icons::{Icon, IconRef, Weight};
use ui_base::theme::rem_from_px;
use view::prelude::*;

#[component]
pub fn ChannelPageHeaderTitle(icon: IconRef, label: Str) -> Node {
    jsx! {
        <div className={styles::headerLeftContent} data-flx="channel.channel-page-header-title.header-left-content">
            <Icon icon={icon} className={styles::headerIcon} size={rem_from_px(20)} weight={Weight::Fill}
                data-flx="channel.channel-page-header-title.header-icon" />
            <span className={styles::headerLabel} data-flx="channel.channel-page-header-title.header-label">{label}</span>
        </div>
    }
}
