// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::app::resettable_states::register;
use crate::*;

/// What these stores begin when the page starts: persistence, reactions, listeners.
pub fn start() {
    navigation::selected_guild::start();
    navigation::selected_channel::start();
    channel::channels::start();
    channel::channel_display_name::start();
    channel::channel_frecency::start();
    channel::publish_nudge::start();
    slowmode::slowmode::start();
    threads::thread_subscriptions::start();
    invite::invites::start();

    register("ChannelFrecency", || channel_frecency().handle_logout());
    register("ChannelPins", || channel_pins().handle_gateway_ready());
    register("ChannelSticker", || channel_sticker().reset());
    register("PublishNudge", || publish_nudge().reset());
    register("NavigationSideEffects", || navigation_side_effects().reset());
    register("SelectedChannel", || selected_channel().reset());
    register("ChannelThreads", || channel_threads().handle_gateway_ready(&[]));
    register("ThreadGuilds", || thread_guilds().reset());
    register("ThreadPanel", || thread_panel().reset());
    register("ThreadRoster", || thread_roster().reset());
    register("ThreadSubscriptions", || thread_subscriptions().reset());
    register("ForumPosts", || forum_posts().reset());
    register("Invites", || invites().reset());
}
