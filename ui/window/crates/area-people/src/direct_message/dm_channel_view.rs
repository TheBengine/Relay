// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/channel_view/DMChannelView.tsx and useVoiceCallChromePinState.ts

use crate::members::use_document_title;
use crate::members::use_member_list_visible::use_member_list_visible;
use base::constants::account_tier_constants::tier_gated_actions;
use base::{tr, Id};
use css::{ChannelIndexPage as styles, DMChannelView as dm_styles};
use icons::ChatTeardropIcon;
use shared::{ChannelChatLayout, ChannelViewScaffold};
use state::channel::channel_utils::{get_dm_display_name, is_system_dm_channel};
use state::component_bus::{COMPACT_VOICE_CALL_EXPANSION_TOGGLE, LAYOUT_RESIZED};
use state::slots::{self, Barrier, BarrierKind, ChannelCall, ChannelHeader, CompactCallSurface, DirectCall, VoiceCallView};
use state::user::account_gates::can_perform;
use state::user::nickname_utils::get_nickname;
use state::{channel_chat_reveal, channels, read_states, relationships, users, Channel, User};
use std::rc::Rc;
use ui::state::context_menu::context_menu;
use ui::Trans;
use view::prelude::*;

/// From features/channel/hooks/useChannelPanelVisibility.ts: says that the messages got more or less room.
fn use_channel_panel_visibility(channel: Id, visible: bool) {
    let before = use_ref(move || (channel, visible));
    use_effect((channel, visible), move || {
        if before.replace((channel, visible)) != (channel, visible) {
            LAYOUT_RESIZED.dispatch(Some(channel));
        }
    });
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

fn gone(title: Str, description: Str, suffix: &str) -> Node {
    let flx = |name: &str| format!("channel.channel-view.dm-channel-view.{name}{suffix}");
    jsx! {
        <div className={dm_styles::emptyState} data-flx={flx("div")}>
            <ChatTeardropIcon weight="fill" className={dm_styles::emptyStateIcon} data-flx={flx("chat-teardrop-icon")} />
            <h2 className={dm_styles::emptyStateTitle} data-flx={flx("h2")}><Trans>{title}</Trans></h2>
            <p className={dm_styles::emptyStateDescription} data-flx={flx("p")}><Trans>{description}</Trans></p>
        </div>
    }
}

/// The composer, or why one cannot write here.
fn composer(channel: &Rc<Channel>, recipient: Option<&Rc<User>>, covered: bool) -> Node {
    let barrier = |kind| slots::CHANNEL_BARRIER.call(Barrier { kind, channel: None });
    if is_system_dm_channel(channel) {
        return barrier(BarrierKind::SystemDm);
    }
    if let Some(user) = recipient.filter(|user| channel.is_dm() && relationships().is_blocked(user.id)) {
        return barrier(BarrierKind::BlockedUser { user: user.id, name: get_nickname(user, None, None) });
    }
    let own = users().get_current_user();
    if own.as_ref().is_some_and(|own| own.is_account_limited()) && !channel.is_personal_notes() {
        return barrier(BarrierKind::AccountLimited);
    }
    let gate = can_perform(own.as_deref(), tier_gated_actions::DIRECT_MESSAGE, false);
    if !gate.allowed && channel.is_dm() {
        return slots::ACCOUNT_GATE.call(gate);
    }
    slots::CHANNEL_TEXTAREA.call((channel.clone(), covered))
}

#[component]
pub fn DMChannelView(channel_id: Id) -> Node {
    let Some(channel) = channels().get_channel(channel_id) else {
        return gone(tr!("Conversation not found"), tr!("This conversation is no longer available."), "");
    };
    jsx! { <KnownConversation key={channel_id} channel={channel} /> }
}

#[component]
fn KnownConversation(channel: Rc<Channel>) -> Node {
    let id = channel.id;
    let recipient = channel.recipient_ids.first().and_then(|user| users().get_user(*user));
    let is_search_active = slots::CHANNEL_SEARCH.call(Some(channel.clone())).is_active;
    use_channel_panel_visibility(id, is_search_active);
    let name = get_dm_display_name(&channel);
    let title = if channel.is_dm() && !name.is_empty() { format!("@{name}").into() } else { name };
    use_document_title(vec![title]);

    let DirectCall { ongoing, call, banner, participants } = slots::USE_DIRECT_CALL.call(channel.clone());
    let ChannelCall { connected, popped_out, fullscreen, expanded: expanded_stored, commands, .. } = call;
    let popped_out = connected && popped_out;
    let member_list_default_hidden = channel.is_group_dm() && connected;
    let is_member_list_visible = use_member_list_visible(Some(id), member_list_default_hidden);
    use_channel_panel_visibility(id, is_member_list_visible);
    let chat_reveal_requested = channel_chat_reveal().is_requested(id);
    let is_expanded = expanded_stored && !chat_reveal_requested;
    let (chrome, is_chrome_pinned, pin_by_header, pin_by_stream_info) = use_chrome_pin();
    let commands = Rc::new(commands);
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
    let toggle_expanded = Callback::new(with!((set_expanded) move |()| set_expanded(!expanded_stored)));
    let newest_toggle = use_latest(with!((toggle_expanded) move |()| toggle_expanded.run()));
    use_effect((id, connected, popped_out), move || {
        connected.then(|| COMPACT_VOICE_CALL_EXPANSION_TOGGLE.subscribe(move |target| {
            if target == id && !popped_out {
                newest_toggle.run();
            }
        }))
    });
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
        if expanded_stored {
            set_expanded(false);
        }
    }));

    if channel.is_dm() && recipient.is_none() {
        return gone(tr!("User not found"), tr!("This user is no longer available."), "--2");
    }
    if let Some(fullscreen_request) = fullscreen.filter(|_| ongoing && !popped_out) {
        let on_close = Callback::new(move |()| {
            set_expanded(false);
            close_fullscreen();
        });
        return jsx! {
            <div className={styles::voiceChannelContainer} data-flx="channel.channel-view.dm-channel-view.voice-channel-container">
                {slots::VOICE_CALL_VIEW.call(VoiceCallView { channel, fullscreen_request, on_close })}
            </div>
        };
    }
    let is_chat_covered = connected && is_expanded && !popped_out;
    let surface = if !ongoing {
        Node::Empty
    } else if popped_out {
        slots::POPPED_OUT_BAR.call(channel.clone())
    } else if connected {
        slots::COMPACT_CALL_SURFACE.call(CompactCallSurface {
            channel: channel.clone(),
            expanded: is_expanded,
            unread_count: read_states().get_unread_count(id),
            live: true,
            fallback: participants,
            reserve_header_chrome: true,
            on_toggle_expanded: toggle_expanded,
            on_fullscreen: commands.as_ref().as_ref().map(|commands| commands.open_fullscreen.clone()),
        })
    } else {
        banner
    };
    let supplement = if connected { slots::CALL_STREAM_INFO.call((channel.clone(), pin_by_stream_info)) } else { Node::Empty };
    let header = jsx! {
        <div
            ref={chrome}
            className={cx![
                (ongoing, styles::voiceActiveHeaderWrapper),
                (connected && !popped_out, styles::voiceActiveHeaderWrapperOverlay),
                (is_chat_covered, styles::voiceActiveHeaderWrapperExpanded)
            ]}
            data-voice-call-header-pinned={is_chrome_pinned.then_some("true")}
            data-flx="channel.channel-view.dm-channel-view.voice-active-header-wrapper"
        >
            {slots::CHANNEL_HEADER.call(ChannelHeader {
                channel: Some(channel.clone()),
                voice_call_supplement: supplement,
                show_members_toggle: channel.is_group_dm(),
                hide_pins: is_system_dm_channel(&channel),
                force_voice_call_style: ongoing,
                member_list_default_hidden,
                on_chrome_pin: Some(pin_by_header),
                ..Default::default()
            })}
            {surface}
        </div>
    };
    let side_panel = if is_search_active {
        Some(jsx! {
            <div className={styles::searchPanel} data-flx="channel.channel-view.dm-channel-view.search-panel">
                {slots::CHANNEL_SEARCH_RESULTS.call(channel.clone())}
            </div>
        })
    } else {
        (channel.is_group_dm() && is_member_list_visible).then(|| slots::CHANNEL_MEMBERS.call(id))
    };
    let chat = jsx! {
        <ChannelChatLayout
            messages={slots::MESSAGE_LIST.call(channel.clone())}
            textarea={composer(&channel, recipient.as_ref(), is_chat_covered)}
        />
    };
    jsx! {
        <ChannelViewScaffold
            className={cx![(ongoing, styles::channelGridVoiceCallActive), (is_chat_covered, styles::channelGridVoiceCallExpanded)]}
            header={header}
            chatArea={chat}
            sidePanel={side_panel}
            chatAreaInert={is_chat_covered}
        />
    }
}
