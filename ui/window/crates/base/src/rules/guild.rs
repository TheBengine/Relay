// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/ChannelConstants.ts

//! Communities and their channels.

use crate::constants::channel_constants::{channel_types, message_types as message};

/// `isGuildVoiceLikeChannelType`
pub fn is_voice_like(kind: u32) -> bool {
    matches!(kind, channel_types::GUILD_VOICE | channel_types::GUILD_STAGE_VOICE)
}

/// `isMessageTypeDeletable`
pub fn is_deletable(kind: u32) -> bool {
    matches!(
        kind,
        message::DEFAULT
            | message::REPLY
            | message::CHANNEL_PINNED_MESSAGE
            | message::USER_JOIN
            | message::CHANNEL_FOLLOW_ADD
            | message::THREAD_CREATED
            | message::STAGE_START
            | message::STAGE_END
            | message::STAGE_SPEAKER
            | message::STAGE_RAISE_HAND
            | message::STAGE_TOPIC
            | message::POLL_RESULT
    )
}

