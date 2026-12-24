// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/LinkChannelCommands.ts

use crate::channel::channel::Channel;
use crate::slots::{OpenLink, OPEN_LINK};
use base::constants::channel_constants::channel_types;
use base::Id;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenLinkChannelOptions {
    pub skip_gate: bool,
}

thread_local! {
    /// Opening a link may lead back here.
    static OPENING: Cell<Option<Id>> = const { Cell::new(None) };
}

pub fn open_link_channel(channel: &Channel, options: OpenLinkChannelOptions) -> bool {
    let Some(url) = channel.url.clone().filter(|url| !url.is_empty() && channel.kind == channel_types::GUILD_LINK) else {
        return false;
    };
    if OPENING.get() == Some(channel.id) {
        return true;
    }
    if !options.skip_gate && crate::guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id) {
        return false;
    }
    let outer = OPENING.replace(Some(channel.id));
    OPEN_LINK.call(OpenLink { url, guild_id: channel.guild_id });
    OPENING.set(outer);
    true
}
