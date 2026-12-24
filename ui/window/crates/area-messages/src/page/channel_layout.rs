// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelLayout.tsx

use crate::thread_questions::use_thread_fetch_on_miss;
use base::{tr, Id};
use css::ChannelLayout as styles;
use icons::SmileySadIcon;
use router::use_params;
use state::{channels, guilds};
use ui::Trans;
use view::prelude::*;

/// The channel `name` of the address stands for.
pub(super) fn use_id_param(name: &str) -> Option<Id> {
    use_params().get(name).and_then(|id| Id::parse(id))
}

#[component]
pub fn ChannelLayout(children: Node) -> Node {
    let route_guild_id = use_id_param("guildId");
    let channel_id = use_id_param("channelId");
    let channel = channel_id.and_then(|id| channels().get_channel(id));
    let guild_id = route_guild_id.or(channel.as_ref().and_then(|channel| channel.guild_id));
    let guild = guild_id.and_then(|id| guilds().get_guild(id));
    let looked_up = if channel.is_some() { None } else { channel_id };
    let thread_lookup_pending = use_thread_fetch_on_miss(guild.as_ref().and(guild_id), looked_up);
    if guild.is_some() && channel.is_none() {
        if thread_lookup_pending {
            return Node::Empty;
        }
        return jsx! {
            <main className={styles::channelNotFoundContainer} aria-label={tr!("Channel")} data-flx="channel.channel-layout.channel-not-found-container">
                <div className={styles::channelNotFoundContent} data-flx="channel.channel-layout.channel-not-found-content">
                    <SmileySadIcon className={styles::channelNotFoundIcon} data-flx="channel.channel-layout.channel-not-found-icon" />
                    <h1 className={styles::channelNotFoundTitle} data-flx="channel.channel-layout.channel-not-found-title">
                        <Trans>{tr!("This is not the channel you're looking for.")}</Trans>
                    </h1>
                    <p className={styles::channelNotFoundDescription} data-flx="channel.channel-layout.channel-not-found-description">
                        <Trans>{tr!("The channel you're looking for may have been deleted or you may not have access to it.")}</Trans>
                    </p>
                </div>
            </main>
        };
    }
    let label = match &channel {
        Some(channel) => tr!("{name} channel", name = channel.name.clone().unwrap_or_default()),
        None => tr!("Channel"),
    };
    jsx! {
        <main className={styles::channelLayoutContainer} aria-label={label} data-flx="channel.channel-layout.channel-layout-container">
            {children}
        </main>
    }
}
