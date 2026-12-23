// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/input_keybind/KeybindCommands.ts

use base::Str;

macro_rules! commands {
    ($($name:ident = $word:literal,)*) => {
        /// What a shortcut does; the words are the stored ones.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum KeybindCommand { $($name),* }

        impl KeybindCommand {
            pub const ALL: &'static [KeybindCommand] = &[$(KeybindCommand::$name),*];

            pub const fn as_str(self) -> &'static str {
                match self { $(KeybindCommand::$name => $word),* }
            }
            /// `resolveKeybindCommand`
            pub fn parse(word: &str) -> Option<Self> {
                match word { $($word => Some(KeybindCommand::$name),)* _ => None }
            }
        }
    };
}
commands! {
    MessageEdit = "message_edit",
    MessageEditPrev = "message_edit_prev",
    MessageEditNext = "message_edit_next",
    MessageDelete = "message_delete",
    MessagePin = "message_pin",
    MessageReact = "message_react",
    MessageReply = "message_reply",
    MessageReplyPrev = "message_reply_prev",
    MessageReplyNext = "message_reply_next",
    MessageForward = "message_forward",
    MessageSpeak = "message_speak",
    MessageCopyText = "message_copy_text",
    MessageMarkUnread = "message_mark_unread",
    MessageFocusTextarea = "message_focus_textarea",
    NavSectionPrev = "nav_section_prev",
    NavSectionNext = "nav_section_next",
    NavGuildPrev = "nav_guild_prev",
    NavGuildNext = "nav_guild_next",
    NavChannelPrev = "nav_channel_prev",
    NavChannelNext = "nav_channel_next",
    NavHistoryBack = "nav_history_back",
    NavHistoryForward = "nav_history_forward",
    NavUnreadPrev = "nav_unread_prev",
    NavUnreadNext = "nav_unread_next",
    NavMentionPrev = "nav_mention_prev",
    NavMentionNext = "nav_mention_next",
    NavCurrentCall = "nav_current_call",
    NavToggleLastGuildDms = "nav_toggle_last_guild_dms",
    NavGuildTabPrev = "nav_guild_tab_prev",
    NavGuildTabNext = "nav_guild_tab_next",
    NavGuildSlot1 = "nav_guild_slot_1",
    NavGuildSlot2 = "nav_guild_slot_2",
    NavGuildSlot3 = "nav_guild_slot_3",
    NavGuildSlot4 = "nav_guild_slot_4",
    NavGuildSlot5 = "nav_guild_slot_5",
    NavGuildSlot6 = "nav_guild_slot_6",
    NavGuildSlot7 = "nav_guild_slot_7",
    NavGuildSlot8 = "nav_guild_slot_8",
    NavGuildSlot9 = "nav_guild_slot_9",
    NavQuickSwitcher = "nav_quick_switcher",
    NavAddGuild = "nav_add_guild",
    DndStart = "dnd_start",
    DndMoveUp = "dnd_move_up",
    DndMoveDown = "dnd_move_down",
    DndDrop = "dnd_drop",
    DndCancel = "dnd_cancel",
    ChatMarkGuildRead = "chat_mark_guild_read",
    ChatMarkChannelRead = "chat_mark_channel_read",
    ChatNewDm = "chat_new_dm",
    ChatTogglePins = "chat_toggle_pins",
    ChatToggleInbox = "chat_toggle_inbox",
    ChatMarkInboxRead = "chat_mark_inbox_read",
    ChatMarkAllInboxRead = "chat_mark_all_inbox_read",
    ChatToggleMemberList = "chat_toggle_member_list",
    ChatToggleEmoji = "chat_toggle_emoji",
    ChatToggleGif = "chat_toggle_gif",
    ChatToggleSticker = "chat_toggle_sticker",
    ChatScrollUp = "chat_scroll_up",
    ChatScrollDown = "chat_scroll_down",
    ChatJumpOldestUnread = "chat_jump_oldest_unread",
    ChatFocusTextarea = "chat_focus_textarea",
    ChatUpload = "chat_upload",
    ChatCopyChannelLink = "chat_copy_channel_link",
    VoiceToggleMute = "voice_toggle_mute",
    VoiceToggleDeafen = "voice_toggle_deafen",
    VoiceAnswerCall = "voice_answer_call",
    VoiceDeclineCall = "voice_decline_call",
    VoiceStartDmCall = "voice_start_dm_call",
    VoiceToggleSoundboard = "voice_toggle_soundboard",
    VoiceToggleCompactCallView = "voice_toggle_compact_call_view",
    MiscHelp = "misc_help",
    MiscSearch = "misc_search",
    MiscOpenContextMenu = "misc_open_context_menu",
    MessageBookmark = "message_bookmark",
    MessageToggleEmbeds = "message_toggle_embeds",
    MessageCopyLink = "message_copy_link",
    MessageCopyId = "message_copy_id",
    ChatToggleSavedMedia = "chat_toggle_saved_media",
    ChatSendVoiceMessage = "chat_send_voice_message",
    VoicePushToTalk = "voice_push_to_talk",
    VoicePushToTalkPriority = "voice_push_to_talk_priority",
    VoicePushToMute = "voice_push_to_mute",
    VoicePriorityVad = "voice_priority_vad",
    VoiceToggleVad = "voice_toggle_vad",
    VoiceToggleCamera = "voice_toggle_camera",
    VoiceSwitchChannel = "voice_switch_channel",
    VoiceDisconnect = "voice_disconnect",
    SystemToggleSettings = "system_toggle_settings",
    SystemToggleShortcutsOverlay = "system_toggle_shortcuts_overlay",
    SystemOpenThemeStudioPopout = "system_open_theme_studio_popout",
    SystemToggleCustomCss = "system_toggle_custom_css",
    SystemToggleDownloads = "system_toggle_downloads",
    SystemZoomIn = "system_zoom_in",
    SystemZoomOut = "system_zoom_out",
    SystemZoomReset = "system_zoom_reset",
    SystemOpenAccountSwitcher = "system_open_account_switcher",
    SystemSwitchAccountNext = "system_switch_account_next",
    SystemSwitchAccountPrev = "system_switch_account_prev",
    SystemSwitchAccountRecent = "system_switch_account_recent",
    SystemJumpAccountMention = "system_jump_account_mention",
    NavQuickSwitcherAccounts = "nav_quick_switcher_accounts",
    SystemSwitchAccountSlot1 = "system_switch_account_slot_1",
    SystemSwitchAccountSlot2 = "system_switch_account_slot_2",
    SystemSwitchAccountSlot3 = "system_switch_account_slot_3",
    SystemSwitchAccountSlot4 = "system_switch_account_slot_4",
    SystemSwitchAccountSlot5 = "system_switch_account_slot_5",
    SystemSwitchAccountSlot6 = "system_switch_account_slot_6",
    SystemSwitchAccountSlot7 = "system_switch_account_slot_7",
    SystemSwitchAccountSlot8 = "system_switch_account_slot_8",
    SystemSwitchAccountSlot9 = "system_switch_account_slot_9",
}
use KeybindCommand::*;

impl From<KeybindCommand> for Str {
    fn from(command: KeybindCommand) -> Self {
        Str::Static(command.as_str())
    }
}

pub const ACCOUNT_SWITCHER_SLOT_ACTIONS: [KeybindCommand; 9] = [
    SystemSwitchAccountSlot1,
    SystemSwitchAccountSlot2,
    SystemSwitchAccountSlot3,
    SystemSwitchAccountSlot4,
    SystemSwitchAccountSlot5,
    SystemSwitchAccountSlot6,
    SystemSwitchAccountSlot7,
    SystemSwitchAccountSlot8,
    SystemSwitchAccountSlot9,
];

impl KeybindCommand {
    /// `isAccountKeybindCommand`: these are kept for all accounts together.
    pub fn is_account(self) -> bool {
        matches!(
            self,
            SystemOpenAccountSwitcher
                | SystemSwitchAccountNext
                | SystemSwitchAccountPrev
                | SystemSwitchAccountRecent
                | SystemJumpAccountMention
                | NavQuickSwitcherAccounts
        ) || ACCOUNT_SWITCHER_SLOT_ACTIONS.contains(&self)
    }

    /// `relayHasShortcut` of relay/host/RelayKeybinds.ts, where the reasons stand.
    pub fn is_in_relay(self) -> bool {
        !self.is_account()
            && !matches!(
                self,
                MessageForward
                    | MessageToggleEmbeds
                    | MessageCopyLink
                    | MessageCopyId
                    | ChatCopyChannelLink
                    | VoiceToggleSoundboard
                    | VoicePushToTalk
                    | VoicePushToTalkPriority
                    | VoicePushToMute
                    | VoicePriorityVad
                    | VoiceToggleVad
                    | SystemToggleDownloads
            )
    }
}
