// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/HighlightCommands.ts

use crate::autocomplete;
use base::Id;

pub fn highlight_channel(channel_id: Id) {
    autocomplete().highlight_channel(channel_id);
}

pub fn clear_channel_highlight() {
    autocomplete().highlight_channel_clear();
}
