// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/MentionFeedFilters.ts

use base::wire;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MentionFilters {
    pub include_everyone: bool,
    pub include_roles: bool,
    pub include_guilds: bool,
}

pub const DEFAULT_MENTION_FILTERS: MentionFilters =
    MentionFilters { include_everyone: true, include_roles: true, include_guilds: true };

impl Default for MentionFilters {
    fn default() -> Self {
        DEFAULT_MENTION_FILTERS
    }
}

pub fn message_matches_mention_type_filters(message: &wire::Message, filters: MentionFilters) -> bool {
    let has_roles = message.mention_roles.value().is_some_and(|roles| !roles.is_empty());
    (filters.include_everyone || !message.mention_everyone.or(false)) && (filters.include_roles || !has_roles)
}
