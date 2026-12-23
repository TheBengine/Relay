// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/lexical/composer/guildNavigationMentions.ts

use super::composer_insert_payload::ComposerInsertPayload;
use super::textarea_segment_manager::MentionSegmentType;
use crate::core::wide::Wide;

pub const ROLES_NAVIGATION_ID: &str = "roles";
/// From packages/constants/src/GuildConstants.ts
pub const ROLES_PAGE_MENTION_TOKEN: &str = "<id:roles>";

pub fn create_roles_navigation_payload(display: Wide) -> ComposerInsertPayload {
    ComposerInsertPayload::Mention {
        mention_type: MentionSegmentType::Navigation,
        id: ROLES_NAVIGATION_ID.into(),
        display,
        wire: ROLES_PAGE_MENTION_TOKEN.into(),
    }
}
