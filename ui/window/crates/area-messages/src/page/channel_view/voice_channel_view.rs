// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/GuildChannelView.tsx (voice and stage channels) and useVoiceCallChromePinState.ts

use super::guild_channel_chat_area::GuildChannelChatArea;
use super::guild_channel_view::side_panel;
use crate::list::ChannelMessages;
use crate::page::{channel_icon, ChannelHeader};
use base::perm::Permissions;
use base::tr;
use css::ChannelIndexPage as styles;
use shared::{ChannelChatLayout, ChannelViewScaffold};
use state::component_bus::COMPACT_VOICE_CALL_EXPANSION_TOGGLE;
use state::slots::{self, ChannelCall, CompactCallSurface, StagePrejoin, VoiceCallView};
use state::{channel_chat_reveal, permission, read_states, Channel, Guild};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::state::context_menu::context_menu;
use ui_base::tooltip::Tooltip;
use view::prelude::*;

#[component]
fn VoiceChannelJoinEmptyState(channel: Rc<Channel>, on_join: Callback, submitting: bool) -> Node {
    let is_locked = !permission().can(Permissions::CONNECT, &*channel);
    let button = jsx! {
        <Button variant={ButtonVariant::Primary} onClick={(!is_locked).then_some(on_join)} disabled={is_locked} fitContent submitting={submitting}
            data-flx="channel.channel-view.guild-channel-view.voice-channel-join-empty-state.button.join">
            {tr!("Join voice channel")}
        </Button>
    };
    let name = channel.name.clone().filter(|name| !name.is_empty());
    jsx! {
        <div className={styles::voiceJoinEmptyState} data-flx="channel.channel-view.guild-channel-view.voice-channel-join-empty-state.voice-join-empty-state">
            <div className={styles::voiceJoinEmptyContent} data-flx="channel.channel-view.guild-channel-view.voice-channel-join-empty-state.voice-join-empty-content">
                <div className={styles::voiceJoinEmptyMark} aria-hidden="true"
                    data-flx="channel.channel-view.guild-channel-view.voice-channel-join-empty-state.voice-join-empty-mark">
                    {channel_icon(&channel, styles::voiceJoinEmptyIcon,
                        "channel.channel-view.guild-channel-view.voice-channel-join-empty-state.voice-join-empty-icon")}
                </div>
                {name.map(|name| jsx! {
                    <h2 className={styles::voiceJoinEmptyTitle}
                        data-flx="channel.channel-view.guild-channel-view.voice-channel-join-empty-state.voice-join-empty-title">
                        {name}
                    </h2>
                })}
                {if is_locked {
                    jsx! {
                        <Tooltip text={tr!("You don't have permission to join this voice channel")}>
                            <span className={styles::voiceJoinDisabledWrap}
                                data-flx="channel.channel-view.guild-channel-view.voice-channel-join-empty-state.voice-join-disabled-wrap">
                                {button}
                            </span>
                        </Tooltip>
                    }
                } else {
                    button
                }}
                {slots::VOICE_E2EE_INDICATOR.call(channel)}
            </div>
        </div>
    }
}

/// The header stays over a call while something of it is open.
fn use_chrome_pin() -> (Ref<Option<HtmlElement>>, bool, Callback<bool>, Callback<bool>) {
    let chrome = use_ref(|| None::<HtmlElement>);
    let by_header = use_state(|| false);
    let by_stream_info = use_state(|| false);
    let target = context_menu().current().and_then(|menu| menu.target);
    let by_menu = chrome.get().zip(target).is_some_and(|(chrome, target)| chrome.contains(Some(&target)));
    let set_by_header = use_callback((), move |pinned: bool| by_header.set(pinned));
    let set_by_stream_info = use_callback((), move |pinned: bool| by_stream_info.set(pinned));
    (chrome, by_header.get() || by_stream_info.get() || by_menu, set_by_header, set_by_stream_info)
}

#[component]
pub fn VoiceChannelView(channel: Rc<Channel>, guild: Rc<Guild>, is_member_list_visible: bool, is_search_active: bool) -> Node {
    let id = channel.id;
    let is_stage = channel.is_stage();
    let call = slots::USE_CHANNEL_CALL.call(channel.clone());
    let ChannelCall { connected, popped_out, fullscreen, joining, expanded: expanded_stored, commands } = call;
    let commands = Rc::new(commands);
    let unread_count = read_states().get_unread_count(id);
    let chat_reveal_requested = channel_chat_reveal().is_requested(id);
    let is_expanded = expanded_stored && !chat_reveal_requested;
    let (chrome, is_chrome_pinned, pin_by_header, pin_by_stream_info) = use_chrome_pin();
    let set_expanded = with!((commands) move |expanded: bool| {
        if let Some(commands) = &*commands {
            commands.set_expanded.call(expanded);
        }
    });
    let close_fullscreen = with!((commands) move || {
        if let Some(commands) = &*commands {
            commands.close_fullscreen.run();
        }
    });
    let toggle_expanded = Callback::new(with!((set_expanded) move |()| set_expanded(!is_expanded)));
    let newest_toggle = use_latest(with!((toggle_expanded) move |()| toggle_expanded.run()));
    use_effect((id, popped_out), move || {
        COMPACT_VOICE_CALL_EXPANSION_TOGGLE.subscribe(move |target| {
            if target == id && !popped_out {
                newest_toggle.run();
            }
        })
    });
    use_effect((channel.guild_id, id, is_stage), with!((channel) move || {
        let stop = slots::WATCH_STAGE.call((channel.guild_id.filter(|_| is_stage)?, id))?;
        Some(move || stop.run())
    }));
    let was_fullscreen = use_ref(|| false);
    use_effect(fullscreen.is_some(), with!((set_expanded) move || {
        if was_fullscreen.replace(fullscreen.is_some()) && fullscreen.is_none() {
            set_expanded(false);
        }
    }));
    use_effect(chat_reveal_requested, with!((set_expanded, close_fullscreen) move || {
        if !chat_reveal_requested {
            return;
        }
        channel_chat_reveal().consume(id);
        if fullscreen.is_some() {
            close_fullscreen();
        }
        if is_stage {
            slots::OPEN_STAGE_CHAT.call(id);
        } else if expanded_stored {
            set_expanded(false);
        }
    }));

    if let Some(fullscreen_request) = fullscreen.filter(|_| !popped_out) {
        let on_close = Callback::new(move |()| {
            close_fullscreen();
            set_expanded(false);
        });
        return jsx! {
            <div className={cx![styles::voiceChannelContainer, styles::voiceChannelFullscreenShell]}
                data-flx="channel.channel-view.guild-channel-view.voice-channel">
                {slots::VOICE_CALL_VIEW.call(VoiceCallView { channel, fullscreen_request, on_close })}
            </div>
        };
    }
    let on_join = Callback::new(with!((commands) move |()| {
        if let Some(commands) = &*commands {
            commands.join.run();
        }
    }));
    let fallback = if connected {
        Node::Empty
    } else if is_stage {
        slots::STAGE_PREJOIN.call(StagePrejoin { channel: channel.clone(), on_join, submitting: joining })
    } else {
        jsx! { <VoiceChannelJoinEmptyState channel={&channel} onJoin={on_join} submitting={joining} /> }
    };
    let surface = |expanded: bool, reserve_header_chrome: bool| {
        slots::COMPACT_CALL_SURFACE.call(CompactCallSurface {
            channel: channel.clone(),
            expanded,
            unread_count,
            live: connected,
            fallback: fallback.clone(),
            reserve_header_chrome,
            on_toggle_expanded: toggle_expanded.clone(),
            on_fullscreen: commands.as_ref().as_ref().filter(|_| connected).map(|commands| commands.open_fullscreen.clone()),
        })
    };
    if is_stage && !popped_out {
        let header = jsx! {
            <div className={styles::stageShell} data-flx="channel.channel-view.guild-channel-view.stage-shell">
                <div className={styles::stageMain} data-flx="channel.channel-view.guild-channel-view.stage-main">
                    {slots::STAGE_HEADER.call(channel.clone())}
                    {surface(true, false)}
                </div>
                {slots::STAGE_SIDE_PANEL.call((channel.clone(), chat_reveal_requested))}
            </div>
        };
        return jsx! {
            <ChannelViewScaffold
                className={cx![styles::channelGridVoiceCallActive, styles::channelGridVoiceCallExpanded, styles::stageGrid]}
                header={header} chatArea={Node::Empty} chatAreaInert={true} />
        };
    }
    let is_surface_expanded = is_expanded && !popped_out;
    let shows_members = is_member_list_visible && !is_search_active;
    let supplement = if connected { slots::CALL_STREAM_INFO.call((channel.clone(), pin_by_stream_info)) } else { Node::Empty };
    let header = jsx! {
        <div
            ref={chrome}
            className={cx![
                styles::voiceActiveHeaderWrapper,
                (connected && !popped_out, styles::voiceActiveHeaderWrapperOverlay),
                (is_surface_expanded, styles::voiceActiveHeaderWrapperExpanded)
            ]}
            data-voice-call-header-pinned={is_chrome_pinned.then_some("true")}
            data-flx="channel.channel-view.guild-channel-view.voice-active-header-wrapper"
        >
            <ChannelHeader channel={channel.clone()} showMembersToggle={true} showPins={true} forceVoiceCallStyle={!popped_out}
                memberListDefaultHiddenForChannel={true} voiceCallHeaderSupplement={supplement} onVoiceCallChromePinChange={pin_by_header} />
            {if popped_out { slots::POPPED_OUT_BAR.call(channel.clone()) } else { surface(is_surface_expanded, connected) }}
        </div>
    };
    let chat = jsx! {
        <ChannelChatLayout
            messages={jsx! { <ChannelMessages key={channel.id} channel={&channel} allowAutoAck={!is_surface_expanded} /> }}
            textarea={jsx! { <GuildChannelChatArea channel={&channel} inputSuppressed={is_surface_expanded} /> }}
        />
    };
    jsx! {
        <ChannelViewScaffold
            className={cx![styles::channelGridVoiceCallActive, (is_surface_expanded, styles::channelGridVoiceCallExpanded)]}
            header={header}
            chatArea={chat}
            sidePanel={side_panel(&channel, &guild, is_search_active, shows_members, "channel.channel-view.guild-channel-view.search-panel")}
            showMemberListDivider={shows_members}
            chatAreaInert={is_surface_expanded}
        />
    }
}
