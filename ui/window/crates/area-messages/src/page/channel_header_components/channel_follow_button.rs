// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_header_components/ChannelFollowButton.tsx

use state::channel::channel_follow_utils::{can_follow_announcement_channel, follow_channel_descriptor, follow_descriptor};
use state::{slots, Channel};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use view::prelude::*;

#[component]
pub fn ChannelFollowButton(channel: Rc<Channel>, class_name: Option<Str>) -> Node {
    if !can_follow_announcement_channel(&channel) {
        return Node::Empty;
    }
    let id = channel.id;
    jsx! {
        <Button
            variant={ButtonVariant::Secondary}
            superCompact
            fitContent
            className={class_name}
            aria-label={follow_channel_descriptor()}
            onClick={move || slots::OPEN_CHANNEL_FOLLOW.call(id)}
            data-flx="channel.channel-header-components.channel-follow-button.button.open-follow-modal"
        >
            {follow_descriptor()}
        </Button>
    }
}
