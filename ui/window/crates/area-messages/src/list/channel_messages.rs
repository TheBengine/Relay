// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelMessages.tsx

use state::Channel;
use std::rc::Rc;
use view::prelude::*;

/// `Messages` of the source: the column with the messages of a channel.
#[component]
pub fn ChannelMessages(channel: Rc<Channel>, #[default(true)] allow_auto_ack: bool) -> Node {
    let _ = (channel, allow_auto_ack);
    Node::default()
}
