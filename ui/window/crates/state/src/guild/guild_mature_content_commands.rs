// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/commands/GuildMatureContentCommands.ts

use crate::guild_mature_content_agree;
use base::Id;

pub fn agree_to_channel(channel_id: Id) {
    guild_mature_content_agree().agree_to_channel(channel_id);
}

pub fn agree_to_category(category_id: Id) {
    guild_mature_content_agree().agree_to_category(category_id);
}

pub fn agree_to_guild(guild_id: Id) {
    guild_mature_content_agree().agree_to_guild(guild_id);
}
