// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/app/router/components/GuildChannelRouter.tsx

use base::Id;
use state::channel::channel_ordering::pick_default_guild_channel_id;
use state::navigation::navigation::NavigationMode;
use state::navigation::navigation_commands::select_channel;
use state::{channel_threads, channels, selected_channel, slots, thread_guilds};
use view::prelude::*;

fn resolve_default_channel_id(guild: Id) -> Option<Id> {
    let mut selected = selected_channel().selected_channel_ids().get(&guild);
    let threads_active = thread_guilds().is_active(guild);
    let thread = selected.filter(|_| threads_active).and_then(|id| channels().get_channel(id));
    if let Some(thread) = thread.filter(|channel| channel.is_thread()) {
        if channel_threads().get_thread(thread.id).is_some() {
            return Some(thread.id);
        }
        selected = thread.parent_id;
    }
    pick_default_guild_channel_id(guild, &channels().get_guild_channels(guild), selected, threads_active)
}

/// A community without a channel in the address goes to the one that was open last, or to its first.
#[component]
pub fn GuildChannelRouter(guild: Id, children: Node) -> Node {
    let pathname = router::use_location().pathname();
    let at_root = pathname == format!("/channels/{guild}");
    let channel = if at_root { resolve_default_channel_id(guild) } else { None };
    use_effect((guild, channel), move || {
        if channel.is_some() {
            select_channel(Some(guild), channel, None, NavigationMode::Replace);
        }
    });
    // The page alone, until the list of channels is there.
    if !slots::GUILD_LAYOUT.is_filled() {
        return children;
    }
    slots::GUILD_LAYOUT.call(children)
}
