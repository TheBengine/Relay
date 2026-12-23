// SPDX-License-Identifier: AGPL-3.0-or-later

//! P13: community and channel settings.

mod channel;
mod dialogs;
pub mod expressions;
mod forum;
mod guild;
mod invite_accept_modal;
mod invite_list;
mod invites;
mod webhook;

use base::Str;
use state::slots;
use ui::Trans;
use view::prelude::*;

/// Fills the slots this area owns. Runs once, before anything is drawn.
pub fn register() {
    slots::INVITE_LIST_PART.fill(invite_list::invite_list_part);
    slots::INVITE_ACCEPT.fill(invite_accept_modal::open);
    slots::ACCEPT_INVITE.fill(|code: Str| state::invite::invite_commands::open_accept_modal(&code));
    slots::OPEN_GUILD_SETTINGS.fill(|(guild, tab)| guild::guild_settings_modal::open(guild, tab));
    slots::OPEN_CHANNEL_SETTINGS.fill(|(channel, tab)| channel::channel_settings_modal::open(channel, tab));
}

/// A sentence as the source's `<Trans>` draws it.
fn said(text: impl Into<Str>) -> Node {
    let text = text.into();
    jsx! { <Trans>{text}</Trans> }
}
