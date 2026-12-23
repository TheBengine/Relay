// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/components/modals/tabs/keybinds_tab/shared.ts
// (only the order and the keys of the list; the settings page has the rest)

use base::{tr, Str};
use state::input::input_keybind::{DefaultsShortcutDisplayKind, KeybindConfig, KeybindSection};
use state::input::keybind_commands::KeybindCommand::{self, *};
use state::input::keybind_utils::format_key_combo_parts;
use ui::keybind_hint::KeyCombo;

pub const DEFAULT_KEYBIND_SECTIONS: [KeybindSection; 8] = [
    KeybindSection::Defaults,
    KeybindSection::Messages,
    KeybindSection::Navigation,
    KeybindSection::DragAndDrop,
    KeybindSection::Chat,
    KeybindSection::VoiceAndVideo,
    KeybindSection::Accounts,
    KeybindSection::Misc,
];

fn display_order(section: KeybindSection) -> &'static [KeybindCommand] {
    match section {
        KeybindSection::Defaults => &[],
        KeybindSection::Messages => &[
            MessageReply,
            MessageReplyPrev,
            MessageReplyNext,
            MessageEdit,
            MessageEditPrev,
            MessageEditNext,
            MessageDelete,
            MessageReact,
            MessageForward,
            MessagePin,
            MessageMarkUnread,
            MessageCopyText,
            MessageSpeak,
            MessageFocusTextarea,
        ],
        KeybindSection::Navigation => &[
            NavQuickSwitcher,
            NavSectionPrev,
            NavSectionNext,
            NavGuildPrev,
            NavGuildNext,
            NavChannelPrev,
            NavChannelNext,
            NavToggleLastGuildDms,
            NavHistoryBack,
            NavHistoryForward,
            NavUnreadPrev,
            NavUnreadNext,
            NavMentionPrev,
            NavMentionNext,
            NavCurrentCall,
            NavAddGuild,
        ],
        KeybindSection::DragAndDrop => &[DndStart, DndMoveUp, DndMoveDown, DndDrop, DndCancel],
        KeybindSection::Chat => &[
            ChatFocusTextarea,
            ChatUpload,
            ChatToggleEmoji,
            ChatToggleGif,
            ChatToggleSticker,
            ChatToggleSavedMedia,
            ChatSendVoiceMessage,
            ChatTogglePins,
            ChatToggleInbox,
            ChatToggleMemberList,
            ChatScrollUp,
            ChatScrollDown,
            ChatJumpOldestUnread,
            ChatMarkChannelRead,
            ChatMarkGuildRead,
            ChatMarkInboxRead,
            ChatMarkAllInboxRead,
            ChatNewDm,
            ChatCopyChannelLink,
        ],
        KeybindSection::VoiceAndVideo => {
            &[VoiceToggleMute, VoiceToggleDeafen, VoiceToggleSoundboard, VoiceStartDmCall, VoiceAnswerCall, VoiceDeclineCall]
        }
        KeybindSection::Accounts => &[
            SystemOpenAccountSwitcher,
            SystemSwitchAccountRecent,
            SystemSwitchAccountPrev,
            SystemSwitchAccountNext,
            SystemJumpAccountMention,
            NavQuickSwitcherAccounts,
        ],
        KeybindSection::Misc => &[MiscSearch, MiscOpenContextMenu, MiscHelp, SystemToggleDownloads],
    }
}

/// What the list does not name comes last, as it stood.
pub fn sort_by_section_display_order(section: KeybindSection, entries: &mut [KeybindConfig]) {
    let order = display_order(section);
    entries.sort_by_key(|entry| order.iter().position(|action| *action == entry.action).unwrap_or(usize::MAX));
}

/// The keys of an entry as they are drawn, one text for each.
pub fn chips_for_default_entry(entry: &KeybindConfig, mac: bool) -> Vec<Str> {
    let key = |key: &'static str| format_key_combo_parts(&KeyCombo { key: key.into(), ..KeyCombo::default() }, mac);
    match entry.defaults_shortcut_display_kind {
        Some(DefaultsShortcutDisplayKind::AnyKey) => vec![tr!("Any key")],
        Some(DefaultsShortcutDisplayKind::SpaceOrEnter) => [key(" "), key("Enter")].concat(),
        None => format_key_combo_parts(&entry.combo, mac),
    }
}
