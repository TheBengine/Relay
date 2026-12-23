// SPDX-License-Identifier: AGPL-3.0-or-later

//! P2: community sidebar and channel list.

mod awaiting;
mod channel;
mod guild;
mod invite;
mod layout;
mod menus;

use state::slots;
use view::jsx;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::GUILD_LAYOUT.fill(|page| {
        use layout::guild_layout::GuildLayout;
        jsx! { <GuildLayout>{page}</GuildLayout> }
    });
    slots::CHANNEL_ICON.fill(channel::channel_icon::channel_icon);
    slots::OPEN_INVITE.fill(invite::invite_modal::open);
}
