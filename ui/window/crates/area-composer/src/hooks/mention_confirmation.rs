// SPDX-License-Identifier: AGPL-3.0-or-later
// From checkMentionConfirmation in fluxer_app/src/features/messaging/hooks/useTextareaSubmit.ts

//! Whether so many people would be told that the person is asked first.

use base::constants::guild_constants::guild_operations::MEMBER_LIST_UPDATES;
use base::constants::status_constants::status_types::{INVISIBLE, OFFLINE};
use base::{Id, Permissions, Str};
use host::timers::sleep;
use markdown::text::refs::parse_message_markdown_refs;
use markdown_ast::MentionKind;
use state::messaging::mention_confirmation_state_machine::{MentionConfirmationInfo, MentionType};
use state::{channel_member_count, channels, guild_members, guilds, member_sidebar, permission, presence};
use std::collections::HashSet;

const MENTION_EVERYONE_THRESHOLD: u32 = 50;
const MENTION_COUNT_LOAD_TIMEOUT_MS: f64 = 1500.0;

struct Candidate {
    kind: MentionType,
    member_ids: HashSet<Id>,
    member_count: u32,
    role: Option<(Id, Str)>,
}

/// All, and those that are online.
fn get_authoritative_mention_counts(guild_id: Id, channel_id: Id) -> Option<(u32, u32)> {
    if let Some(counts) = channel_member_count().get_counts(guild_id, channel_id) {
        return Some((counts.member_count, counts.online_count));
    }
    let list = member_sidebar().get_list(guild_id, channel_id).filter(|list| list.has_received_initial_payload)?;
    Some((list.member_count, list.online_count))
}

async fn ensure_mention_counts_loaded(guild_id: Id, channel_id: Id) {
    let has_counts = || rx::untracked(|| get_authoritative_mention_counts(guild_id, channel_id).is_some());
    let guild = rx::untracked(|| guilds().get_guild(guild_id));
    if has_counts() || guild.is_none_or(|guild| guild.disabled_operations & MEMBER_LIST_UPDATES != 0) {
        return;
    }
    rx::untracked(|| channel_member_count().request_counts(guild_id, &[channel_id], true, None));
    let deadline = base::time::now() + MENTION_COUNT_LOAD_TIMEOUT_MS;
    while !has_counts() && base::time::now() < deadline {
        sleep(50.0).await;
    }
}

fn find_candidates(guild_id: Id, channel_id: Id, mentions: &[MentionKind], may_mention_everyone: bool) -> Vec<Candidate> {
    let members = guild_members().get_members(guild_id);
    let guild = guilds().get_guild(guild_id);
    let counts = get_authoritative_mention_counts(guild_id, channel_id);
    let mut candidates = Vec::new();
    let mut offer = |kind, member_ids: HashSet<Id>, count: Option<u32>, role| {
        let member_count = count.unwrap_or(member_ids.len() as u32);
        if member_count > MENTION_EVERYONE_THRESHOLD {
            candidates.push(Candidate { kind, member_ids, member_count, role });
        }
    };
    if may_mention_everyone && mentions.contains(&MentionKind::Everyone) {
        let count = counts.map(|(all, _)| all).or_else(|| guild.as_ref().map(|guild| guild.member_count));
        offer(MentionType::Everyone, members.iter().map(|member| member.user.id).collect(), count, None);
    }
    if may_mention_everyone && mentions.contains(&MentionKind::Here) {
        let ids = members.iter().map(|member| member.user.id);
        let here = ids.filter(|id| ![OFFLINE, INVISIBLE].contains(&&*presence().get_status(*id))).collect();
        offer(MentionType::Here, here, counts.map(|(_, online)| online), None);
    }
    let mut seen = HashSet::new();
    for mention in mentions {
        let MentionKind::Role { id } = mention else { continue };
        let Some(id) = Id::parse(id).filter(|id| *id != guild_id && seen.insert(*id)) else { continue };
        let Some(role) = guilds().get_guild_role(guild_id, id) else { continue };
        if may_mention_everyone || role.mentionable {
            let with_role = members.iter().filter(|member| member.has_role(id)).map(|member| member.user.id).collect();
            offer(MentionType::Role, with_role, None, Some((id, role.name.clone())));
        }
    }
    candidates
}

/// What to ask, if anything.
pub async fn check_mention_confirmation(
    channel_id: Id,
    guild_id: Option<Id>,
    content: &Str,
    source_content: &Str,
    tts: bool,
) -> Option<MentionConfirmationInfo> {
    let guild_id = guild_id?;
    let mentions = parse_message_markdown_refs(content).mentions;
    if mentions.is_empty() {
        return None;
    }
    let may_mention_everyone = rx::untracked(|| {
        channels().get_channel(channel_id).is_some_and(|channel| permission().can(Permissions::MENTION_EVERYONE, &channel))
    });
    if may_mention_everyone && mentions.iter().any(|mention| matches!(mention, MentionKind::Everyone | MentionKind::Here)) {
        ensure_mention_counts_loaded(guild_id, channel_id).await;
    }
    let candidates = rx::untracked(|| find_candidates(guild_id, channel_id, &mentions, may_mention_everyone));
    let unique: HashSet<Id> = candidates.iter().flat_map(|candidate| candidate.member_ids.iter().copied()).collect();
    let is_alone = candidates.len() == 1;
    let priority = |kind: MentionType| match kind {
        MentionType::Everyone => 3,
        MentionType::Here => 2,
        MentionType::Role => 1,
    };
    // The first of those that weigh the same.
    let highest = candidates.into_iter().rev().max_by_key(|candidate| (candidate.member_count, priority(candidate.kind)))?;
    let member_count = if is_alone || highest.kind == MentionType::Everyone {
        highest.member_count
    } else {
        highest.member_count.max(unique.len() as u32)
    };
    let (role_id, role_name) = highest.role.unzip();
    Some(MentionConfirmationInfo {
        mention_type: highest.kind,
        member_count,
        content: content.clone(),
        source_content: source_content.clone(),
        tts,
        role_id,
        role_name,
    })
}
