// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/direct_message/DirectMessageLayout.tsx (without the phone's page)

use super::direct_message_list::DMList;
use super::dm_channel_view::DMChannelView;
use super::dm_friends_view::DMFriendsView;
use super::empty_state_view::EmptyStateView;
use base::{tr, Id};
use css::DirectMessageLayout as styles;
use router::use_params;
use state::{runtime_config, slots, users};
use view::prelude::*;

/// The conversation of the address, else `children`: the page inside. Empty: the friends page.
#[component]
pub fn DMLayout(children: Node) -> Node {
    let config = runtime_config();
    let channel = use_params().get("channelId").and_then(|id| Id::parse(id));
    let content = if let Some(id) = channel {
        jsx! { <DMChannelView channelId={id} /> }
    } else if !matches!(children, Node::Empty) {
        children
    } else if !config.friends_disabled() {
        let account = users().current_user_id().map(|id| id.to_string()).unwrap_or_default();
        jsx! { <DMFriendsView key={account} /> }
    } else if config.direct_messages_disabled() {
        jsx! { <EmptyStateView title={tr!("No communities yet")} subtitle={tr!("Open an invite link to join a community.")} /> }
    } else {
        Node::Empty
    };
    if slots::CALL_FULLSCREEN.is_filled() && slots::CALL_FULLSCREEN.call(()) {
        return jsx! {
            <div className={cx![styles::dmLayoutContainer, styles::dmLayoutContainerFullscreen]}
                data-flx="channel.direct-message.dm-layout.dm-layout-container.fullscreen">
                <div key="content" className={cx![styles::contentColumn, styles::contentColumnFullscreen]}
                    data-flx="channel.direct-message.dm-layout.content-column.fullscreen">
                    <div className={cx![styles::contentInner, styles::contentInnerFullscreen]}
                        data-flx="channel.direct-message.dm-layout.content-inner.fullscreen">
                        {content}
                    </div>
                </div>
            </div>
        };
    }
    jsx! {
        <div className={styles::dmLayoutContainer} data-flx="channel.direct-message.dm-layout.dm-layout-container">
            <nav className={styles::dmListColumn} aria-label={tr!("Direct messages")} data-jump-section="channels"
                data-flx="channel.direct-message.dm-layout.dm-list-column--2">
                <DMList />
            </nav>
            <div className={styles::contentColumn} data-flx="channel.direct-message.dm-layout.content-column--2">
                <main className={styles::contentInner} data-flx="channel.direct-message.dm-layout.content-inner--2">{content}</main>
            </div>
        </div>
    }
}
