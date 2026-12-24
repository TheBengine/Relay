// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/commands/ChannelStickerCommands.ts

use crate::channel_sticker;
use base::Id;

pub fn remove_pending_sticker(channel_id: Id) {
    channel_sticker().remove_pending_sticker(channel_id);
}
