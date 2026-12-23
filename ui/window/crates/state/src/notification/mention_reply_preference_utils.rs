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

/// One of `mention_reply_preferences`.
pub fn resolve_mention_reply_preference(author_id: Id, guild_id: Option<Id>) -> u32 {
    let member = guild_id.and_then(|guild| guild_members().get_member(guild, author_id));
    if let Some(member) = member.filter(|member| member.mention_flags != NO_PREFERENCE) {
        return member.mention_flags;
    }
    users().get_user(author_id).map_or(NO_PREFERENCE, |author| author.mention_flags)
}

pub fn get_reply_mention_preference_conflict(
    mentioning: bool,
    preference: u32,
) -> Option<ReplyMentionPreferenceConflict> {
    match preference {
        PREFER_MENTION if !mentioning => Some(ReplyMentionPreferenceConflict::PrefersMention),
        PREFER_NO_MENTION if mentioning => Some(ReplyMentionPreferenceConflict::PrefersNoMention),
        _ => None,
    }
}

/// `fallback`: what the person chose last, if anything.
pub fn get_default_reply_mention(
    author_id: Id,
    is_own_message: bool,
    guild_id: Option<Id>,
    fallback: Option<bool>,
) -> bool {
    if is_own_message || guild_id.is_none() {
        return false;
    }
    match resolve_mention_reply_preference(author_id, guild_id) {
        PREFER_MENTION => true,
        PREFER_NO_MENTION => false,
        _ => fallback.unwrap_or(true),
    }
}
