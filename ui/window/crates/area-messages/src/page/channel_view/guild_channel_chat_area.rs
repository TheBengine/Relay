// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/GuildChannelChatArea.tsx, without the developers' options

use crate::page::barriers::Barrier;
use crate::page::verification_barrier::VerificationBarrier;
use state::slots::{self, BarrierKind};
use state::{guild_verification, guilds, users, Channel};
use std::rc::Rc;
use view::prelude::*;

pub(super) fn passes_verification(channel: &Channel) -> bool {
    channel.is_private() || channel.guild_id.is_some_and(|guild| guild_verification().can_access_guild(guild))
}

/// The composer, or why there is none. `AnnouncementFollowBarrier` never stands here: Relay cannot copy
/// announcements to another channel, so there is nothing to follow.
#[component]
pub fn GuildChannelChatArea(channel: Rc<Channel>, input_suppressed: bool) -> Node {
    let guild = channel.guild_id.and_then(|id| guilds().get_guild(id));
    if guild.is_some_and(|guild| guild.visiting) {
        return Node::Empty;
    }
    if users().current_user().is_some_and(|user| user.is_account_limited()) {
        return jsx! { <Barrier kind={BarrierKind::AccountLimited} /> };
    }
    if passes_verification(&channel) {
        slots::CHANNEL_TEXTAREA.call((channel, input_suppressed))
    } else {
        jsx! { <VerificationBarrier channel={channel} /> }
    }
}
