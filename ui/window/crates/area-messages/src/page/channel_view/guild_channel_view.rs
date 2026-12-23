// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/GuildChannelView.tsx

use super::guild_channel_chat_area::{passes_verification, GuildChannelChatArea};
use super::voice_channel_view::VoiceChannelView;
use crate::list::ChannelMessages;
use crate::page::mature_content_channel_gate::MatureContentChannelGate;
use crate::page::ChannelHeader;
use crate::pending::{is_thread_panel_open, use_member_list_visible};
use base::Id;
use css::ChannelIndexPage as styles;
use shared::{ChannelChatLayout, ChannelViewScaffold};
use state::component_bus::LAYOUT_RESIZED;
use state::guild::guild_mature_content_agree::MatureContentGateReason;
use state::{channels, guild_mature_content_agree, guilds, slots, Channel, Guild};
use std::rc::Rc;
use view::prelude::*;

/// From features/channel/hooks/useChannelPanelVisibility.ts: says that the messages got more or less room.
pub fn use_channel_panel_visibility(channel: Option<Id>, visible: bool) {
    let before = use_ref(move || (channel, visible));
    use_effect((channel, visible), move || {
        let before = before.replace((channel, visible));
        if channel.is_some() && before != (channel, visible) {
            LAYOUT_RESIZED.dispatch(channel);
        }
    });
}

/// The results of the search, or the people, beside the messages.
pub(super) fn side_panel(channel: &Rc<Channel>, guild: &Rc<Guild>, search: bool, members: bool, name: &'static str) -> Option<Node> {
    if search {
        return Some(jsx! { <div className={styles::searchPanel} data-flx={name}>{slots::CHANNEL_SEARCH_RESULTS.call(channel.clone())}</div> });
    }
    // A Relay thread is open to everyone in its channel.
    let parent = channel.parent_id.filter(|_| channel.is_thread()).and_then(|parent| channels().get_channel(parent));
    members.then(|| slots::CHANNEL_MEMBERS.call((parent.unwrap_or_else(|| channel.clone()), guild.clone())))
}

/// `ThreadSplitView`; without its owner just the page.
fn thread_split(parent: &Rc<Channel>, page: Node) -> Node {
    if !slots::THREAD_SPLIT_VIEW.is_filled() {
        return page;
    }
    slots::THREAD_SPLIT_VIEW.call((parent.clone(), page))
}

#[component]
pub fn GuildChannelView(channel_id: Id, guild_id: Option<Id>) -> Node {
    let channel = channels().get_channel(channel_id);
    let guild = guild_id.and_then(|id| guilds().get_guild(id));
    let is_voice = channel.as_ref().is_some_and(|channel| channel.is_voice_like());
    let is_member_list_visible = use_member_list_visible(Some(channel_id), is_voice);
    let is_search_active = slots::CHANNEL_SEARCH.call(channel.clone()).is_active;
    use_channel_panel_visibility(Some(channel_id), is_search_active);
    use_channel_panel_visibility(Some(channel_id), is_member_list_visible);
    use_effect((is_search_active, channel.clone()), with!((channel) move || {
        let channel = channel.filter(|_| is_search_active)?;
        Some(Listener::with(&dom::document(), "keydown", Listen::CAPTURE, move |e: web::KeyboardEvent| {
            if e.key() == "Escape" {
                slots::HIDE_CHANNEL_SEARCH.call(channel.clone());
            }
        }))
    }));
    let title = channel.as_ref().map(|channel| {
        let sign = if channel.is_voice_like() { "" } else { "#" };
        let own = Str::from(format!("{sign}{}", channel.name.as_deref().unwrap_or_default()));
        std::iter::once(own).chain(guild.as_ref().map(|guild| guild.name.clone())).collect::<Vec<_>>()
    });
    slots::USE_DOCUMENT_TITLE.call(title.unwrap_or_default());

    let (Some(guild), Some(channel)) = (guild, channel) else { return Node::Empty };
    let gate_reason = guild_mature_content_agree().get_gate_reason(Some(channel_id), guild_id);
    if gate_reason != MatureContentGateReason::None {
        let scope = guild_mature_content_agree().get_resolved_context(Some(channel_id), guild_id).scope;
        return jsx! {
            <div className={styles::channelGrid} data-flx="channel.channel-view.guild-channel-view.channel-grid">
                <ChannelHeader channel={channel} showMembersToggle={false} showPins={false} />
                <MatureContentChannelGate channelId={channel_id} guildId={guild.id} scope={scope} reason={gate_reason} />
            </div>
        };
    }
    if channel.is_thread_only() {
        return thread_split(&channel, slots::FORUM_CHANNEL.call(channel.clone()));
    }
    if is_voice {
        return jsx! { <VoiceChannelView channel={channel} guild={guild} isMemberListVisible={is_member_list_visible} isSearchActive={is_search_active} /> };
    }
    let shows_members = is_member_list_visible && !is_search_active && !is_thread_panel_open(Some(&channel));
    let composer = if channel.is_thread() && passes_verification(&channel) {
        slots::THREAD_COMPOSER.call(channel.clone())
    } else {
        jsx! { <GuildChannelChatArea channel={&channel} /> }
    };
    let page = jsx! {
        <ChannelViewScaffold
            header={jsx! { <ChannelHeader channel={channel.clone()} showMembersToggle={true} showPins={true} /> }}
            chatArea={jsx! {
                <ChannelChatLayout messages={jsx! { <ChannelMessages key={channel.id} channel={&channel} /> }} textarea={composer} />
            }}
            sidePanel={side_panel(&channel, &guild, is_search_active, shows_members, "channel.channel-view.guild-channel-view.search-panel--2")}
            showMemberListDivider={shows_members}
        />
    };
    thread_split(&channel, page)
}
