// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/MessageViewContext.ts and CollapsedMessageVisibilityContext.ts

use state::{Channel, GuildRole, Message};
use std::rc::Rc;
use view::prelude::*;

/// `MessagePreviewContext`: not in a channel, but in the settings or in a list such as the pins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MessagePreviewContext {
    Settings,
    ListPopout,
}

#[derive(Clone, PartialEq, Default)]
pub struct MessagePreviewOverrides {
    pub username_color: Option<Str>,
    pub display_name: Option<Str>,
    /// `Some(None)`: certainly no icon.
    pub icon_role: Option<Option<Rc<GuildRole>>>,
}

#[derive(Clone, PartialEq)]
pub struct MessageViewContextValue {
    pub channel: Rc<Channel>,
    pub message: Rc<Message>,
    pub should_group: bool,
    pub is_hovering: bool,
    pub message_display_compact: bool,
    pub preview_context: Option<MessagePreviewContext>,
    pub preview_overrides: Option<MessagePreviewOverrides>,
    /// `true`: without asking.
    pub handle_delete: Callback<bool>,
    pub on_popout_toggle: Option<Callback<bool>>,
    pub suppress_message_actions: bool,
    pub on_heading_activate: Option<Callback>,
}

pub static MESSAGE_VIEW_CONTEXT: Context<Option<MessageViewContextValue>> = Context::new(|| None);

/// Says whether a message of somebody blocked was unfolded.
#[derive(Clone, PartialEq)]
pub struct CollapsedMessageVisibility {
    pub is_message_revealed: Callback<Rc<Message>, bool>,
}

pub static COLLAPSED_MESSAGE_VISIBILITY: Context<Option<CollapsedMessageVisibility>> = Context::new(|| None);

/// `useCollapsedMessageVisibility().isMessageRevealed`
pub fn use_is_message_revealed() -> impl Fn(&Rc<Message>) -> bool {
    let known = use_context(&COLLAPSED_MESSAGE_VISIBILITY);
    move |message| known.as_ref().is_some_and(|known| known.is_message_revealed.call(message.clone()))
}
