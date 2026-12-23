// SPDX-License-Identifier: AGPL-3.0-or-later
// From BaseMediaProps in fluxer_app/src/features/channel/components/embeds/media/MediaTypes.ts, and what
// MessageViewContext gives to pictures and files.

use base::{Id, Str};
use state::{Channel, Message};
use std::rc::Rc;
use view::{Callback, Context};

/// Where a picture, recording or file stands.
#[derive(Clone, Default, PartialEq)]
pub struct MediaPlace {
    pub message: Option<Rc<Message>>,
    pub attachment_id: Option<Id>,
    pub embed_index: Option<usize>,
    pub content_hash: Option<Str>,
    pub nsfw: bool,
    /// Shown somewhere else than in its channel: pins, search, a question before deleting.
    pub is_preview: bool,
    /// Which of the forwarded messages in `message`.
    pub snapshot_index: Option<usize>,
    pub on_delete: Option<Callback<bool>>,
}

impl MediaPlace {
    pub fn channel_id(&self) -> Option<Id> {
        self.message.as_ref().map(|message| message.channel_id)
    }
    pub fn message_id(&self) -> Option<Id> {
        self.message.as_ref().map(|message| message.id)
    }
    /// Whether the menu of the right mouse button opens.
    pub fn has_menu(&self) -> bool {
        self.message.is_some() && (!self.is_preview || self.snapshot_index.is_some())
    }
}

/// What the message list knows about the message around a picture.
#[derive(Clone, Default, PartialEq)]
pub struct MessageMedia {
    pub channel: Option<Rc<Channel>>,
    pub handle_delete: Option<Callback<bool>>,
    pub on_popout_toggle: Option<Callback<bool>>,
}

pub static MESSAGE_MEDIA: Context<MessageMedia> = Context::new(MessageMedia::default);
