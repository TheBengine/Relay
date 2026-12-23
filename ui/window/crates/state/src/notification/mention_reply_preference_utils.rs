// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/notification/utils/MentionReplyPreferenceUtils.ts

use crate::{guild_members, users};
use base::constants::user_constants::mention_reply_preferences::{NO_PREFERENCE, PREFER_MENTION, PREFER_NO_MENTION};
use base::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyMentionPreferenceConflict {
    PrefersMention,
    PrefersNoMention,
}

/// `MentionReplyPreferences`; what is said in the community goes before what is said for all.
pub fn resolve_mention_reply_preference(author_id: Id, guild_id: Option<Id>) -> u32 {
    let member = guild_id.and_then(|guild_id| guild_members().get_member(guild_id, author_id));
    if let Some(flags) = member.map(|member| member.mention_flags).filter(|flags| *flags != NO_PREFERENCE) {
        return flags;
    }
    users().get_user(author_id).map_or(NO_PREFERENCE, |author| author.mention_flags)
}

pub fn get_reply_mention_preference_conflict(mentioning: bool, preference: u32) -> Option<ReplyMentionPreferenceConflict> {
    match (mentioning, preference) {
        (false, PREFER_MENTION) => Some(ReplyMentionPreferenceConflict::PrefersMention),
        (true, PREFER_NO_MENTION) => Some(ReplyMentionPreferenceConflict::PrefersNoMention),
        _ => None,
    }
}

pub fn get_default_reply_mention(author_id: Id, is_own_message: bool, guild_id: Option<Id>, fallback_mention: Option<bool>) -> bool {
    if is_own_message || guild_id.is_none() {
        return false;
    }
    match resolve_mention_reply_preference(author_id, guild_id) {
        PREFER_MENTION => true,
        PREFER_NO_MENTION => false,
        _ => fallback_mention.unwrap_or(true),
    }
}
