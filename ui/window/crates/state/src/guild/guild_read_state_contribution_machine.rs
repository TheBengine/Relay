// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildReadStateContributionMachine.ts

use base::constants::notification_constants::message_notifications::{ALL_MESSAGES, NO_MESSAGES, ONLY_MENTIONS};

#[derive(Clone, Copy, Debug)]
pub struct GuildReadStateContributionInput {
    pub is_eligible_text_channel: bool,
    pub is_private: bool,
    pub unread_badges_level: Option<i64>,
    pub is_muted_for_unread: bool,
    pub has_unread: bool,
    pub mention_count: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GuildReadStateContribution {
    pub mention_allowed: bool,
    pub unread_allowed: bool,
    pub mention_count: u32,
}

pub fn resolve_guild_read_state_contribution(input: GuildReadStateContributionInput) -> GuildReadStateContribution {
    let eligible = input.is_private || input.is_eligible_text_channel;
    let level = input.unread_badges_level;
    let unread_allowed = eligible
        && input.has_unread
        && (input.is_private
            || level == Some(ALL_MESSAGES)
            || (level != Some(NO_MESSAGES) && level != Some(ONLY_MENTIONS) && !input.is_muted_for_unread));
    GuildReadStateContribution {
        mention_allowed: eligible && input.mention_count > 0,
        unread_allowed,
        mention_count: input.mention_count,
    }
}
