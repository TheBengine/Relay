// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/ChannelViewScaffold.tsx

use css::ChannelIndexPage as styles;
use view::prelude::*;

#[component]
pub fn ChannelViewScaffold(
    header: Node,
    chat_area: Node,
    /// `None`: no place for it at all.
    side_panel: Option<Node>,
    show_member_list_divider: bool,
    class_name: Option<Str>,
    chat_area_inert: bool,
) -> Node {
    jsx! {
        <div className={cx![styles::channelGrid, class_name]} data-flx="channel.channel-view.channel-view-scaffold.channel-grid">
            <div data-flx="channel.channel-view.channel-view-scaffold.div">{header}</div>
            <div className={styles::contentGrid} data-flx="channel.channel-view.channel-view-scaffold.content-grid">
                {show_member_list_divider.then(|| jsx! {
                    <div className={styles::memberListDivider} data-flx="channel.channel-view.channel-view-scaffold.member-list-divider" />
                })}
                <div
                    className={styles::chatAreaSlot}
                    aria-hidden={chat_area_inert.then_some(true)}
                    inert={chat_area_inert}
                    data-flx="channel.channel-view.channel-view-scaffold.chat-area-slot"
                >
                    {chat_area}
                </div>
                {side_panel.map(|panel| jsx! {
                    <div
                        className={styles::sidePanelSlot}
                        data-jump-section="side-panel"
                        data-flx="channel.channel-view.channel-view-scaffold.side-panel-slot"
                    >
                        {panel}
                    </div>
                })}
            </div>
        </div>
    }
}
