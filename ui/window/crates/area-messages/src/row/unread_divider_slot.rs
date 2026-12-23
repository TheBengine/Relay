// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/UnreadDividerSlot.tsx

use base::{tr, Id};
use css::{ChannelDivider as divider, ChannelMessages as styles};
use view::prelude::*;

/// Keeps its place between two messages, so that the line can come and go without moving them.
#[component]
pub fn UnreadDividerSlot(before_id: Option<Id>, after_id: Option<Id>, visible: bool) -> Node {
    jsx! {
        <div className={styles::unreadSlot} aria-hidden="true" id={visible.then_some("new-messages-bar")}
            data-visible={visible.then_some("1")} data-flx="channel.unread-divider-slot.unread-slot"
            data-divider-slot="unread" data-before-id={before_id.map(|id| id.to_string())}
            data-after-id={after_id.map(|id| id.to_string())}>
            <div className={divider::unreadContainer} data-flx="channel.unread-divider-slot.div">
                <div className={divider::unreadLine} data-flx="channel.unread-divider-slot.div--2" />
                <span className={divider::unreadBadge} data-flx="channel.unread-divider-slot.span"><ui::Trans>{tr!("New")}</ui::Trans></span>
            </div>
        </div>
    }
}
