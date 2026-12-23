// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/hooks/useChannelHoverPreload.ts

use base::constants::channel_constants::channel_types;
use base::Id;
use state::Channel;
use std::rc::Rc;
use view::prelude::*;

const CHANNEL_HOVER_PRELOAD_DELAY_MS: i32 = 220;

#[derive(Clone, PartialEq)]
pub struct ChannelHoverPreload {
    pub schedule_channel_preload: Callback,
    pub cancel_channel_preload: Callback,
    pub preload_channel_now: Callback,
}

pub fn use_channel_hover_preload(channel: Option<Rc<Channel>>, guild: Option<Id>, enabled: bool) -> ChannelHoverPreload {
    let timer = use_ref(|| None::<Timer>);
    let cancel_channel_preload = use_callback((), move |()| timer.set(None));
    let preload_channel_now = use_callback(
        (channel.clone(), enabled, guild),
        with!((channel) move |()| {
            // Not dropped here: this may be the timer's own call.
            if let Some(timer) = timer.take() {
                view::queue_microtask(move || drop(timer));
            }
            let Some(channel) = channel.as_ref().filter(|channel| {
                enabled && !matches!(channel.kind, channel_types::GUILD_CATEGORY | channel_types::GUILD_LINK)
            }) else {
                return;
            };
            if channel.is_thread_only() || (channel.is_thread() && !state::thread_guilds().is_active(channel.guild_id)) {
                return;
            }
            if !preload_latest_page(channel.id, guild.or(channel.guild_id)) {
                ensure_members_for_cached_channel_messages(channel.id);
            }
        }),
    );
    let schedule_channel_preload = use_callback(
        (channel.is_some(), enabled, preload_channel_now.clone()),
        with!((preload_channel_now, channel) move |()| {
            if enabled && channel.is_some() {
                let run = preload_channel_now.clone();
                timer.set(Some(Timer::after(CHANNEL_HOVER_PRELOAD_DELAY_MS, move || run.run())));
            }
        }),
    );
    use_effect((), move || move || timer.set(None));
    ChannelHoverPreload { schedule_channel_preload, cancel_channel_preload, preload_channel_now }
}

/// `MessagingMessages.preloadLatestPage`; false when they are there already
pub fn preload_latest_page(channel: Id, guild: Option<Id>) -> bool {
    state::messaging_messages().preload_latest_page(channel, guild)
}
/// `MessageCommands.ensureMembersForMessages(MessagingMessages.getCachedMessages(channelId))`
pub fn ensure_members_for_cached_channel_messages(channel: Id) {
    let Some(cached) = state::messaging_messages().get_cached_messages(channel) else { return };
    let messages = cached.to_array();
    view::spawn(async move { state::messaging::message_commands::ensure_members_for_messages(&messages).await });
}
