// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/keybindings/keybind_manager/handlers/defaultHandlers.ts

use super::keybind_manager::{KeybindManager, KeybindPress};
use super::keybind_navigation::Direction::{self, *};
use super::runtime_keybinds::HoldAction;
use crate::component_bus::{self as bus, ExpressionTab, FocusTextarea};
use crate::input::input_keybind::input_keybind;
use crate::input::keybind_commands::KeybindCommand::{self, *};
use crate::read_state::read_state_commands::bulk_ack_channels;
use crate::read_state::read_states_shared::in_background;
use crate::messaging::channel_textarea_focus_utils::focus_channel_textarea_from_keybind;
use crate::slots::{self, OpenChannel, VoiceCommand, VOICE_COMMAND};
use crate::*;
use base::Permissions;
use base::{tr, Id};
use ui::commands::modal_commands;
use ui_base::accessibility::{
    accessibility, move_to_adjacent_jump_section, open_context_menu_for_focused_element, AccessibilityPatch,
};
use ui_base::scroll_manager::message_node_selectors::focus_enclosing_message;

const KEYBOARD_SHORTCUTS_CHEATSHEET_MODAL_KEY: &str = "keyboard-shortcuts-cheatsheet";

fn can_open_voice_message_composer_for_channel(channel_id: Id) -> bool {
    channels().get_channel(channel_id).is_some_and(|channel| {
        let can = |what| permission().can(what, permissions::permission::On::Channel(channel_id));
        channel.is_private() || (can(Permissions::SEND_MESSAGES) && can(Permissions::ATTACH_FILES))
    })
}

fn notice(title: base::Str, description: base::Str) -> slots::Confirm {
    slots::Confirm {
        title,
        description,
        primary_text: base::Str::default(),
        primary_variant: "primary",
        on_primary: std::rc::Rc::new(|| ()),
    }
}

fn show_deafened_by_moderators() {
    slots::CONFIRM.call(notice(
        tr!("Deafened by moderators"),
        tr!("You can't undeafen yourself because a moderator deafened you."),
    ));
}

fn own_audio() -> slots::OwnAudio {
    slots::OWN_AUDIO.call(())
}

fn show_push_to_talk_deafened_modal_if_needed() {
    let audio = own_audio();
    if audio.guild_deafened {
        show_deafened_by_moderators();
    } else if audio.deafened {
        slots::CONFIRM.call(slots::Confirm {
            primary_text: tr!("Undeafen"),
            on_primary: std::rc::Rc::new(|| slots::TOGGLE_SELF_DEAFEN.call(())),
            ..notice(
                tr!("You're deafened"),
                tr!("Push-to-talk won't unmute your microphone while you're deafened. Undeafen yourself to talk."),
            )
        });
    }
}

/// Runs when the keys go down.
fn on_press(host: &KeybindManager, action: KeybindCommand, run: impl Fn() + 'static) {
    host.register(action, move |asked| {
        if asked.press {
            run();
        }
    });
}

/// The same with the channel that is open; nothing without one.
fn on_press_in_channel(host: &'static KeybindManager, action: KeybindCommand, run: impl Fn(Id) + 'static) {
    on_press(host, action, move || {
        if let Some(channel_id) = host.current_channel_id() {
            run(channel_id);
        }
    });
}

pub fn register_default_keybind_handlers(host: &'static KeybindManager) {
    register_window_handlers(host);
    super::account_handlers::register_account_keybind_handlers(host);
    register_voice_handlers(host);
    register_chat_handlers(host);
    register_navigation_handlers(host);
}

fn register_window_handlers(host: &'static KeybindManager) {
    on_press(host, NavQuickSwitcher, || slots::TOGGLE_QUICK_SWITCHER.call(()));
    on_press(host, SystemToggleShortcutsOverlay, || {
        let key = KEYBOARD_SHORTCUTS_CHEATSHEET_MODAL_KEY;
        if modal_commands::top_modal_key().as_deref() == Some(key) {
            modal_commands::pop_with_key(key);
        } else {
            modal_commands::push_with_key(|| slots::KEYBOARD_SHORTCUTS_CHEATSHEET.call(()), key);
        }
    });
    on_press(host, MiscSearch, || bus::MESSAGE_SEARCH_OPEN.dispatch(()));
    on_press(host, SystemToggleDownloads, || bus::DOWNLOADS_POPOUT_OPEN.dispatch(()));
    on_press(host, SystemToggleSettings, || slots::OPEN_USER_SETTINGS.call(None));
    on_press(host, SystemOpenThemeStudioPopout, || slots::TOGGLE_QUICK_CSS_EDITOR_FOCUS.call(()));
    on_press(host, SystemToggleCustomCss, || slots::TOGGLE_CUSTOM_CSS.call(()));
    on_press(host, SystemZoomIn, || accessibility().adjust_zoom(true));
    on_press(host, SystemZoomOut, || accessibility().adjust_zoom(false));
    on_press(host, SystemZoomReset, || {
        accessibility().update_settings(AccessibilityPatch { zoom_level: Some(1.0), ..AccessibilityPatch::default() });
    });
    on_press(host, MiscOpenContextMenu, || {
        open_context_menu_for_focused_element();
    });
    on_press(host, NavAddGuild, || {
        if !runtime_config().single_community_enabled() {
            slots::OPEN_ADD_GUILD.call(());
        }
    });
    on_press(host, ChatNewDm, || {
        if runtime_config().dm_picker_available() {
            slots::OPEN_CREATE_DM.call(());
        }
    });
}

/// Held for talking; `needs_ptt`: in which of the two modes it works.
fn register_hold(host: &KeybindManager, action: HoldAction, needs_ptt: bool, apply: Option<fn(bool) -> VoiceCommand>) {
    let tell = move |held| {
        if let Some(command) = apply {
            VOICE_COMMAND.call(command(held));
        }
    };
    host.register(action.command(), move |asked: &KeybindPress| {
        if !asked.press {
            input_keybind().release_hold_source(action, &asked.source_id, move || tell(false));
            return;
        }
        if input_keybind().is_push_to_talk_effective() != needs_ptt {
            return;
        }
        if needs_ptt {
            show_push_to_talk_deafened_modal_if_needed();
        }
        if input_keybind().press_hold_source(action, &asked.source_id) {
            tell(true);
        }
    });
}

fn register_voice_handlers(host: &'static KeybindManager) {
    on_press(host, VoiceToggleMute, || {
        if own_audio().guild_muted {
            slots::CONFIRM.call(notice(
                tr!("Muted by moderators"),
                tr!("You can't unmute yourself because a moderator muted you."),
            ));
        } else {
            slots::TOGGLE_SELF_MUTE.call(());
        }
    });
    on_press(host, VoiceToggleDeafen, || {
        if own_audio().guild_deafened {
            show_deafened_by_moderators();
        } else {
            slots::TOGGLE_SELF_DEAFEN.call(());
        }
    });
    on_press(host, VoiceAnswerCall, || {
        if let Some(channel_id) = slots::INCOMING_CALL.call(()) {
            VOICE_COMMAND.call(VoiceCommand::AcceptCall(channel_id));
        }
    });
    on_press(host, VoiceDeclineCall, || {
        if let Some(channel_id) = slots::INCOMING_CALL.call(()) {
            VOICE_COMMAND.call(VoiceCommand::DeclineCall(channel_id));
        }
    });
    register_hold(host, HoldAction::PushToTalk, true, Some(VoiceCommand::PushToTalk));
    register_hold(host, HoldAction::PushToTalkPriority, true, Some(VoiceCommand::PushToTalk));
    register_hold(host, HoldAction::PushToMute, false, Some(VoiceCommand::PushToMute));
    register_hold(host, HoldAction::PriorityVad, false, None);
    on_press(host, VoiceToggleVad, || input_keybind().toggle_transmit_mode());
    on_press(host, VoiceToggleCamera, || VOICE_COMMAND.call(VoiceCommand::ToggleCamera));
    on_press_in_channel(host, VoiceSwitchChannel, |channel_id| {
        if let Some(channel) = channels().get_channel(channel_id).filter(|channel| channel.is_voice_like()) {
            VOICE_COMMAND.call(VoiceCommand::Connect { guild: channel.guild_id, channel: channel_id });
        }
    });
    on_press(host, VoiceDisconnect, || VOICE_COMMAND.call(VoiceCommand::Disconnect));
    on_press(host, VoiceToggleSoundboard, || bus::SOUNDBOARD_TOGGLE.dispatch(()));
    on_press_in_channel(host, VoiceToggleCompactCallView, |id| bus::COMPACT_VOICE_CALL_EXPANSION_TOGGLE.dispatch(id));
    host.register(VoiceStartDmCall, |asked| {
        let channel = host.current_channel_id().filter(|_| asked.press).and_then(|id| channels().get_channel(id));
        if let Some(channel) = channel.filter(|channel| channel.guild_id.is_none()) {
            let silent = asked.shift_key && !input_keybind().get_by_action(VoiceStartDmCall).combo.shift;
            VOICE_COMMAND.call(VoiceCommand::StartCall { channel: channel.id, silent });
        }
    });
}

fn mark_guild_read(guild_id: Id) {
    let mut unread: Vec<Id> = channels().get_guild_channels(guild_id).iter().map(|channel| channel.id).collect();
    unread.retain(|id| read_states().has_unread(*id));
    // `getUnreadThreadIds`
    if thread_guilds().is_active(guild_id) {
        let threads = channel_threads().get_guild_thread_ids(guild_id);
        unread.extend(threads.iter().copied().filter(|id| {
            (thread_memberships().is_member(*id) && read_states().has_unread(*id)) || read_states().get_mention_count(*id) > 0
        }));
    }
    if !unread.is_empty() {
        in_background(async move { bulk_ack_channels(&unread).await });
    }
}

fn register_chat_handlers(host: &'static KeybindManager) {
    on_press_in_channel(host, ChatCopyChannelLink, |channel_id| {
        if let Some(channel) = channels().get_channel(channel_id) {
            let place = channel.guild_id.unwrap_or(Id::ME);
            let link = format!("{}/channels/{place}/{channel_id}", runtime_config().web_app_base_url());
            slots::COPY_TEXT.call(link.into());
        }
    });
    on_press(host, MessageFocusTextarea, || {
        if !focus_enclosing_message() {
            if let Some(id) = host.current_channel_id() {
                bus::FOCUS_TEXTAREA.dispatch(FocusTextarea { channel: Some(id), enter_keyboard_mode: false });
            }
        }
    });
    on_press(host, ChatScrollUp, || bus::SCROLL_PAGE_UP.dispatch(()));
    on_press(host, ChatScrollDown, || bus::SCROLL_PAGE_DOWN.dispatch(()));
    on_press_in_channel(host, ChatJumpOldestUnread, |channel| {
        if let Some(message) = read_states().get_oldest_unread_jump_target_id(channel) {
            let to = OpenChannel { channel, message: Some(message), back: (None, None), mention: false, shift: false };
            slots::OPEN_CHANNEL.call(to);
        }
    });
    on_press_in_channel(host, ChatMarkChannelRead, |channel_id| {
        // `requestChannelComposerAffordanceDismissal`
        let is_dismissed = bus::TEXTAREA_DISMISS_AFFORDANCE.dispatch_to_first_result(channel_id, |done| *done);
        if is_dismissed.is_none() && read_states().has_unread(channel_id) {
            bus::ESCAPE_PRESSED.dispatch(channel_id);
        }
    });
    on_press(host, ChatMarkGuildRead, || {
        if let Some(guild_id) = host.current_guild_id() {
            mark_guild_read(guild_id);
        }
    });
    on_press(host, ChatMarkAllInboxRead, || slots::MARK_INBOX_READ.call(true));
    on_press(host, ChatMarkInboxRead, || slots::MARK_INBOX_READ.call(false));
    on_press(host, ChatTogglePins, || bus::CHANNEL_PINS_OPEN.dispatch(host.current_channel_id()));
    on_press(host, ChatToggleInbox, || bus::INBOX_OPEN.dispatch(()));
    on_press(host, ChatToggleMemberList, || bus::CHANNEL_MEMBER_LIST_TOGGLE.dispatch(()));
    on_press_in_channel(host, ChatToggleEmoji, |channel_id| {
        let channel_id = active_composer().resolve(channel_id);
        match message_edit().get_editing_message_id(channel_id) {
            Some(message_id) => {
                bus::EDITING_EXPRESSION_PICKER_TAB_TOGGLE.dispatch((channel_id, message_id, ExpressionTab::Emojis));
            }
            None => bus::EXPRESSION_PICKER_TAB_TOGGLE.dispatch((channel_id, ExpressionTab::Emojis)),
        }
    });
    for (action, tab) in [
        (ChatToggleGif, ExpressionTab::Gifs),
        (ChatToggleSticker, ExpressionTab::Stickers),
        (ChatToggleSavedMedia, ExpressionTab::Memes),
    ] {
        on_press_in_channel(host, action, move |channel_id| {
            bus::EXPRESSION_PICKER_TAB_TOGGLE.dispatch((active_composer().resolve(channel_id), tab));
        });
    }
    on_press(host, ChatSendVoiceMessage, || {
        let Some(channel_id) = host.current_channel_id().or_else(|| navigation().channel_id()) else { return };
        let is_taken = bus::TEXTAREA_SEND_VOICE_MESSAGE.dispatch_to_first_result(channel_id, Option::is_some);
        if is_taken.is_none() && can_open_voice_message_composer_for_channel(channel_id) {
            slots::OPEN_VOICE_MESSAGE_COMPOSER.call(channel_id);
        }
    });
    on_press_in_channel(host, ChatFocusTextarea, focus_channel_textarea_from_keybind);
    on_press_in_channel(host, ChatUpload, |channel_id| bus::TEXTAREA_UPLOAD_FILE.dispatch(channel_id));
}

fn go_in_history(delta: i32) {
    if !selected_channel().navigate_viewed_channel_history(delta) && router::history().can_go(delta) {
        router::history().go(delta);
    }
}

fn register_navigation_handlers(host: &'static KeybindManager) {
    on_press(host, NavHistoryBack, || go_in_history(-1));
    on_press(host, NavHistoryForward, || go_in_history(1));
    on_press(host, NavCurrentCall, || {
        let call = slots::VOICE_CONNECTION.call(());
        if let Some(channel_id) = call.channel {
            host.navigate_to_channel(call.guild, channel_id);
        }
    });
    on_press(host, NavToggleLastGuildDms, || match host.current_guild_id() {
        Some(_) => host.navigate_to_direct_messages(),
        None => host.navigate_to_last_community_channel(),
    });
    let slots = [
        NavGuildSlot1,
        NavGuildSlot2,
        NavGuildSlot3,
        NavGuildSlot4,
        NavGuildSlot5,
        NavGuildSlot6,
        NavGuildSlot7,
        NavGuildSlot8,
        NavGuildSlot9,
    ];
    for (slot, action) in slots.into_iter().enumerate() {
        on_press(host, action, move || host.navigate_to_guild_like_slot(slot));
    }
    let both = |next: KeybindCommand, prev: KeybindCommand, run: fn(&KeybindManager, Direction)| {
        on_press(host, next, move || run(host, Next));
        on_press(host, prev, move || run(host, Prev));
    };
    both(NavGuildTabNext, NavGuildTabPrev, KeybindManager::cycle_guild_like_slot);
    both(NavGuildNext, NavGuildPrev, KeybindManager::cycle_guild_like_slot);
    both(NavChannelNext, NavChannelPrev, KeybindManager::cycle_channel_in_current_context);
    both(NavSectionNext, NavSectionPrev, |_, direction| {
        move_to_adjacent_jump_section(direction == Next);
    });
    both(NavUnreadNext, NavUnreadPrev, |host, direction| {
        host.cycle_filtered_channel_in_current_guild(|id| read_states().has_unread(id), direction);
    });
    both(NavMentionNext, NavMentionPrev, |host, direction| {
        host.cycle_filtered_channel_in_current_guild(|id| read_states().get_mention_count(id) > 0, direction);
    });
}
