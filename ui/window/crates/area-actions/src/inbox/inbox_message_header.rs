// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/popouts/InboxMessageHeader.tsx

use super::ChannelSourcePreview;
use css::InboxMessageHeader as styles;
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

#[component]
pub fn InboxMessageHeader(
    channel: Rc<Channel>,
    on_click: Option<Callback>,
    left_adornment: Node,
    right_actions: Node,
    #[default(0)] mention_count: u32,
    #[default(32.0)] avatar_size: f64,
    class_name: Option<Str>,
) -> Node {
    jsx! {
        <div className={cx![styles::header, class_name]} data-flx="messaging.inbox-message-header.header">
            <div className={styles::headerLeft} data-flx="messaging.inbox-message-header.header-left">
                {left_adornment}
                <ChannelSourcePreview channel={channel} onClick={on_click} mentionCount={mention_count} avatarSize={avatar_size} />
            </div>
            {(!right_actions.is_empty()).then(|| jsx! {
                <div className={styles::headerActions} data-flx="messaging.inbox-message-header.header-actions">{right_actions}</div>
            })}
        </div>
    }
}
