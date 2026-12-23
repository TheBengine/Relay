// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/input/state/InputKeybind.ts: the shortcuts every window begins with

use super::account_keybind_defaults::account_keybind_configs;
use super::input_keybind::{
    DefaultsShortcutDisplayKind::{self, *},
    EditableFocusShortcutBehavior::{self, *},
    KeybindConfig,
    KeybindSection::{self, *},
    Platform,
};
use super::keybind_commands::{KeybindCommand, KeybindCommand::*};
use base::Str;
use ui::keybind_hint::KeyCombo;

/// What the defaults depend on.
pub struct Asked {
    pub on: Platform,
    pub overlay: KeyCombo,
    pub start_dm_call: KeyCombo,
    /// Whether this window keeps the defaults with Ctrl and Alt together, which are AltGr on many keyboards.
    pub ctrl_alt: bool,
    pub self_hosted: bool,
}

fn key(key: &'static str) -> KeyCombo {
    KeyCombo { key: key.into(), ..KeyCombo::default() }
}
fn none() -> KeyCombo {
    KeyCombo::default()
}
fn unset_global() -> KeyCombo {
    none().global()
}

trait Held: Sized {
    fn code(self, code: &'static str) -> Self;
    fn mod_key(self) -> Self;
    fn ctrl(self) -> Self;
    fn alt(self) -> Self;
    fn shift(self) -> Self;
    fn global(self) -> Self;
}
impl Held for KeyCombo {
    fn code(self, code: &'static str) -> Self {
        Self { code: Some(code.into()), ..self }
    }
    /// Ctrl, on a Mac Command.
    fn mod_key(self) -> Self {
        Self { ctrl_or_meta: true, ..self }
    }
    fn ctrl(self) -> Self {
        Self { ctrl: true, ..self }
    }
    fn alt(self) -> Self {
        Self { alt: true, ..self }
    }
    fn shift(self) -> Self {
        Self { shift: true, ..self }
    }
    fn global(self) -> Self {
        Self { global: Some(true), enabled: Some(true), ..self }
    }
}

fn bind(action: KeybindCommand, label: &'static str, section: KeybindSection, combo: KeyCombo) -> KeybindConfig {
    KeybindConfig::new(action, Str::Static(label), section, combo)
}

impl KeybindConfig {
    fn assignable(self) -> Self {
        Self { assignable: true, ..self }
    }
    fn not_typing(self) -> Self {
        Self { ignore_while_typing: true, ..self }
    }
    fn allow_global(self) -> Self {
        Self { allow_global: true, ..self }
    }
    fn keyboard_mode(self) -> Self {
        Self { requires_keyboard_mode: true, ..self }
    }
    fn on_message(self) -> Self {
        Self { requires_message_focus: true, ..self.keyboard_mode() }
    }
    fn informational(self) -> Self {
        Self { informational_only: true, ..self }
    }
    fn hidden(self) -> Self {
        Self { hide_from_defaults: true, ..self }
    }
    fn shown_as(self, kind: DefaultsShortcutDisplayKind) -> Self {
        Self { defaults_shortcut_display_kind: Some(kind), ..self }
    }
    fn in_editable(self, behavior: EditableFocusShortcutBehavior) -> Self {
        Self { editable_focus_behavior: Some(behavior), ..self }
    }
}

/// Browsers keep these for themselves (`WEB_BROWSER_RESERVED_DEFAULT_ACTIONS`).
fn without_browser_reserved_defaults(mut config: KeybindConfig, apple: bool) -> KeybindConfig {
    match config.action {
        NavGuildTabPrev | NavGuildTabNext | NavAddGuild | ChatNewDm | SystemZoomIn | SystemZoomOut | SystemZoomReset => {
            config.combo = none();
        }
        _ if !apple || !config.combo.has_key() => {}
        SystemSwitchAccountNext | SystemSwitchAccountPrev => config.combo = none(),
        NavToggleLastGuildDms => config.combo = key("ArrowRight").alt().shift().mod_key(),
        _ => {}
    }
    config
}

/// `getDefaultKeybinds`
#[rustfmt::skip]
pub fn get_default_keybinds(asked: &Asked) -> Vec<KeybindConfig> {
    let Asked { on, overlay, start_dm_call, ctrl_alt, self_hosted } = asked;
    let (on, ctrl_alt) = (*on, *ctrl_alt);
    let mut all = vec![
        bind(SystemToggleShortcutsOverlay, "Show keybind list", Defaults, overlay.clone()),
        bind(MessageEdit, "Edit message", Messages, key("e")).on_message(),
        bind(MessageDelete, "Delete message", Messages, key("Backspace")).on_message(),
        bind(MessagePin, "Pin message", Messages, key("p")).on_message(),
        bind(MessageReact, "Add reaction", Messages, key("+")).on_message(),
        bind(MessageReply, "Reply to message", Messages, key("r")).on_message(),
        bind(MessageReplyPrev, "Reply to messages above or below", Messages, key("ArrowUp").mod_key()),
        bind(MessageReplyNext, "Reply to messages above or below", Messages, key("ArrowDown").mod_key()),
        bind(MessageEditPrev, "Edit your messages above or below", Messages, key("ArrowUp").mod_key().shift()),
        bind(MessageEditNext, "Edit your messages above or below", Messages, key("ArrowDown").mod_key().shift()),
        bind(MessageForward, "Forward message", Messages, key("f")).on_message(),
        bind(MessageSpeak, "Read message aloud", Messages, key("s")).on_message(),
        bind(MessageCopyText, "Copy text", Messages, key("c").mod_key()).on_message(),
        bind(MessageMarkUnread, "Mark as unread", Messages, key("Enter").alt()).on_message(),
        bind(MessageFocusTextarea, "Focus text area", Messages, key("Escape")).keyboard_mode(),
        bind(NavSectionPrev, "Move between sections of the app", Navigation, key("F6").shift()).in_editable(Allow),
        bind(NavSectionNext, "Move between sections of the app", Navigation, key("F6")).in_editable(Allow),
        bind(NavGuildPrev, "Switch between communities", Navigation, if ctrl_alt { key("ArrowUp").mod_key().alt() } else { none() }),
        bind(NavGuildNext, "Switch between communities", Navigation, if ctrl_alt { key("ArrowDown").mod_key().alt() } else { none() }),
        bind(NavChannelPrev, "Switch between channels", Navigation, key("ArrowUp").alt()),
        bind(NavChannelNext, "Switch between channels", Navigation, key("ArrowDown").alt()),
        bind(NavHistoryBack, "Move back through viewed channel history", Navigation, if on.apple { key("[").mod_key() } else { key("ArrowLeft").alt() }).not_typing().in_editable(Allow),
        bind(NavHistoryForward, "Move forward through viewed channel history", Navigation, if on.apple { key("]").mod_key() } else { key("ArrowRight").alt() }).not_typing().in_editable(Allow),
        bind(NavUnreadPrev, "Jump between unread channels", Navigation, key("ArrowUp").alt().shift()),
        bind(NavUnreadNext, "Jump between unread channels", Navigation, key("ArrowDown").alt().shift()),
        bind(NavMentionPrev, "Jump between unread channels with mentions", Navigation, if ctrl_alt { key("ArrowUp").mod_key().alt().shift() } else { none() }),
        bind(NavMentionNext, "Jump between unread channels with mentions", Navigation, if ctrl_alt { key("ArrowDown").mod_key().alt().shift() } else { none() }),
        bind(NavCurrentCall, "Jump to the current call", Navigation, key("v").mod_key().alt().shift()),
        bind(NavToggleLastGuildDms, "Toggle between last community and DMs", Navigation, if ctrl_alt { key("ArrowRight").mod_key().alt() } else { none() }),
        bind(NavGuildTabPrev, "Switch to previous community or DMs", Navigation, key("Tab").ctrl().shift()),
        bind(NavGuildTabNext, "Switch to next community or DMs", Navigation, key("Tab").ctrl()),
        bind(NavGuildSlot1, "Go to direct messages", Navigation, key("1").mod_key()),
        bind(NavGuildSlot2, "Go to first community", Navigation, key("2").mod_key()),
        bind(NavGuildSlot3, "Go to second community", Navigation, key("3").mod_key()),
        bind(NavGuildSlot4, "Go to third community", Navigation, key("4").mod_key()),
        bind(NavGuildSlot5, "Go to fourth community", Navigation, key("5").mod_key()),
        bind(NavGuildSlot6, "Go to fifth community", Navigation, key("6").mod_key()),
        bind(NavGuildSlot7, "Go to sixth community", Navigation, key("7").mod_key()),
        bind(NavGuildSlot8, "Go to seventh community", Navigation, key("8").mod_key()),
        bind(NavGuildSlot9, "Go to eighth community", Navigation, key("9").mod_key()),
        bind(NavQuickSwitcher, "Toggle quick switcher", Navigation, key("k").mod_key()),
        bind(NavAddGuild, "Create or join a community", Navigation, key("n").mod_key().shift()),
        bind(DndStart, "Start drag and drop", DragAndDrop, key("d").mod_key()).informational(),
        bind(DndMoveUp, "Move", DragAndDrop, key("ArrowUp")).informational(),
        bind(DndMoveDown, "Move", DragAndDrop, key("ArrowDown")).informational(),
        bind(DndDrop, "Drop item", DragAndDrop, key(" ")).informational().shown_as(SpaceOrEnter),
        bind(DndCancel, "Cancel", DragAndDrop, key("Escape")).informational(),
        bind(ChatMarkGuildRead, "Mark community as read", Chat, key("Escape").shift()).in_editable(Allow),
        bind(ChatMarkChannelRead, "Mark channel as read", Chat, key("Escape")),
        bind(ChatNewDm, "Start a group DM", Chat, key("t").mod_key().shift()),
        bind(ChatTogglePins, "Toggle pinned messages", Chat, key("p").mod_key()),
        bind(ChatToggleInbox, "Toggle the inbox", Chat, key("i").mod_key()).not_typing().in_editable(AllowWhenEmpty),
        bind(ChatMarkInboxRead, "Mark top inbox channel as read", Chat, key("e").mod_key().shift()),
        bind(ChatMarkAllInboxRead, "Mark all inbox channels as read", Chat, none()).assignable(),
        bind(ChatToggleMemberList, "Toggle the member list or voice chat", Chat, key("u").mod_key()).in_editable(Allow),
        bind(ChatToggleEmoji, "Toggle the emoji picker", Chat, key("e").mod_key()),
        bind(ChatToggleGif, "Toggle the GIF picker", Chat, key("g").mod_key()),
        bind(ChatToggleSticker, "Toggle the sticker picker", Chat, key("s").mod_key()),
        bind(ChatScrollUp, "Scroll chat up", Chat, key("PageUp")).in_editable(AllowWhenEmpty),
        bind(ChatScrollDown, "Scroll chat down", Chat, key("PageDown")).in_editable(AllowWhenEmpty),
        bind(ChatJumpOldestUnread, "Jump to the oldest unread message", Chat, key("PageUp").shift()).in_editable(Allow),
        bind(ChatFocusTextarea, "Focus the text area", Chat, key("Tab")).shown_as(AnyKey),
        bind(ChatUpload, "Upload a file", Chat, key("u").mod_key().shift()).in_editable(Allow),
        bind(ChatCopyChannelLink, "Copy channel link", Chat, key("l").mod_key().shift()),
        bind(VoiceToggleMute, "Toggle mute", VoiceAndVideo, key("m").mod_key().shift().global()).assignable().allow_global(),
        bind(VoiceToggleDeafen, "Toggle deafen", VoiceAndVideo, key("d").mod_key().shift().global()).assignable().allow_global(),
        bind(VoiceAnswerCall, "Answer the incoming call", VoiceAndVideo, key("Enter").mod_key()),
        bind(VoiceDeclineCall, "Decline the incoming call", VoiceAndVideo, key("Escape")),
        bind(VoiceStartDmCall, "Start a call in a DM or group", VoiceAndVideo, start_dm_call.clone()),
        bind(VoiceToggleSoundboard, "Toggle the soundboard", VoiceAndVideo, key("b").mod_key().shift()).assignable(),
        bind(VoiceToggleCompactCallView, "Expand or collapse compact call view", VoiceAndVideo, key("v").code("KeyV").mod_key().shift()).assignable(),
    ];
    if !self_hosted {
        all.push(bind(MiscHelp, "Open help", Misc, key("h").mod_key().shift()));
    }
    all.extend([
        bind(MiscSearch, "Search messages", Misc, key("f").mod_key()),
        bind(MiscOpenContextMenu, "Open the context menu", Misc, key("F10").shift()),
        bind(SystemToggleSettings, "Open your settings", Misc, key(",").mod_key()).hidden(),
        bind(SystemOpenThemeStudioPopout, "Open quick CSS editor", Misc, key("t").mod_key().alt().shift()).assignable().not_typing().in_editable(Allow),
        bind(SystemToggleCustomCss, "Turn custom CSS on or off", Misc, key("k").mod_key().alt().shift()).assignable().not_typing().in_editable(Allow),
        bind(SystemZoomIn, "Zoom in", Misc, key("=").mod_key()).hidden(),
        bind(SystemZoomOut, "Zoom out", Misc, key("-").mod_key()).hidden(),
        bind(SystemZoomReset, "Reset zoom", Misc, key("0").mod_key()).hidden(),
        bind(MessageBookmark, "Bookmark message", Messages, none()).on_message().assignable().hidden(),
        bind(MessageToggleEmbeds, "Toggle embed suppression", Messages, none()).on_message().assignable().hidden(),
        bind(MessageCopyLink, "Copy message link", Messages, none()).on_message().assignable().hidden(),
        bind(MessageCopyId, "Copy message ID", Messages, none()).on_message().assignable().hidden(),
        bind(ChatToggleSavedMedia, "Toggle saved media", Chat, key("g").mod_key().shift()),
        bind(ChatSendVoiceMessage, "Send voice message", Chat, if ctrl_alt { key("v").code("KeyV").mod_key().alt() } else { none() }).assignable().in_editable(Allow),
        bind(VoicePushToTalk, "Push to talk", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoicePushToTalkPriority, "Push to talk (priority)", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoicePushToMute, "Push to mute", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoicePriorityVad, "Voice activity priority", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoiceToggleVad, "Toggle voice activity", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoiceToggleCamera, "Toggle camera", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoiceSwitchChannel, "Switch voice channel", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
        bind(VoiceDisconnect, "Disconnect from voice", VoiceAndVideo, unset_global()).assignable().allow_global().hidden(),
    ]);
    all.extend(account_keybind_configs(on.apple));
    let mut all: Vec<_> = all.into_iter().map(|config| without_browser_reserved_defaults(config, on.apple)).collect();
    // On Linux Ctrl+Shift+U writes a character by its number.
    if let Some(upload) = all.iter_mut().find(|config| on.linux && config.action == ChatUpload) {
        (upload.ignore_while_typing, upload.editable_focus_behavior) = (true, None);
    }
    all
}
