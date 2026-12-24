// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the shortcuts do in other areas.

use crate::{Channel, Message};
use base::{Id, Str};
use std::rc::Rc;
use view::Node;

/// Each asks first and shows what went wrong, like the entry of the same name in the message's menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MessageCommand {
    /// Only an own message that may be edited.
    Edit,
    Delete,
    Pin,
    React,
    Reply,
    Forward,
    CopyText,
    Speak,
    MarkUnread,
    ToggleBookmark,
    ToggleSuppressEmbeds,
    CopyLink,
    CopyId,
}
#[derive(Clone)]
pub struct AskedOfMessage {
    pub command: MessageCommand,
    pub message: Rc<Message>,
    /// Where it has the focus.
    pub channel: Option<Rc<Channel>>,
}
/// Reply to, or edit, the message before or after the one being replied to or edited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AdjacentMessage {
    pub channel: Id,
    /// Otherwise a reply.
    pub edit: bool,
    pub next: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VoiceCommand {
    /// The key for talking is held, or was let go.
    PushToTalk(bool),
    PushToMute(bool),
    /// Whether a key is needed for talking has changed.
    PushToTalkModeChanged,
    ToggleCamera,
    Connect {
        guild: Option<Id>,
        channel: Id,
    },
    Disconnect,
    /// Call the other side of a direct message; asks and refuses like the button.
    StartCall {
        channel: Id,
        silent: bool,
    },
    AcceptCall(Id),
    DeclineCall(Id),
}

crate::slots! {
    // P3
    pub OPEN_CREATE_DM(());
    // P6
    pub MESSAGE_COMMAND(AskedOfMessage);
    pub ADJACENT_MESSAGE(AdjacentMessage);
    /// `true`: everything in the inbox; `false`: the first unread of its open tab.
    pub MARK_INBOX_READ(bool);
    // P7
    pub OPEN_VOICE_MESSAGE_COMPOSER(Id);
    // P9
    /// Closes it if it is open.
    pub TOGGLE_QUICK_SWITCHER(());
    // P12
    /// The window with all shortcuts.
    pub KEYBOARD_SHORTCUTS_CHEATSHEET(()) -> Node;
    pub TOGGLE_QUICK_CSS_EDITOR_FOCUS(());
    pub TOGGLE_CUSTOM_CSS(());
    // P14
    /// `TtsUtils.speakMessage`: reads this aloud, or stops if something is read already.
    pub SPEAK_TEXT((Str, Option<Id>));
    pub VOICE_COMMAND(VoiceCommand);
    /// The channel of the call that rings.
    pub INCOMING_CALL(()) -> Option<Id>;
    /// Does the call in this channel hide its text field?
    pub CALL_HIDES_TEXTAREA(Id) -> bool;
    // app
    /// Copies and says so in a toast.
    pub COPY_TEXT(Str);
}
