// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/utils/StickerSendUtils.ts

use crate::expressions::guild_sticker::GuildSticker;
use crate::messaging::upload::cloud_upload::cloud_upload;
use crate::{channel_sticker, messaging_drafts};
use base::Id;
use std::rc::Rc;

/// A sticker waits for the message when one is being written, and is sent at once otherwise.
pub fn should_set_pending_sticker(channel_id: Id) -> bool {
    let has_text = !messaging_drafts().get_draft(channel_id).trim().is_empty();
    has_text || !cloud_upload().get_textarea_attachments(channel_id).is_empty()
}

pub fn set_pending_sticker(channel_id: Id, sticker: &GuildSticker) {
    channel_sticker().set_pending_sticker(channel_id, Rc::new(sticker.to_wire()));
}
