// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/ThreadPermissionUtils.ts and fluxer_app/src/features/threads/utils/ThreadActionRules.ts

use crate::channel::channel::Channel;
use crate::{channels, guild_members, guilds, permission, thread_guilds, thread_memberships};
use base::constants::api_error_codes::api_error_codes as codes;
use base::constants::channel_constants::channel_types;
use base::constants::thread_constants::TEXT_THREAD_PARENT_CHANNEL_TYPES;
use base::perm::with_implicit_thread_bits;
use base::{Id, Permissions};
use host::session::session;
use std::rc::Rc;

/// Why not: a code of the server's errors.
pub type ThreadDenial = &'static str;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadActor {
    pub permissions: Permissions,
    pub is_owner: bool,
    pub timed_out: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadFacts {
    pub kind: u32,
    pub archived: bool,
    pub locked: bool,
    pub invitable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreadActorContext {
    pub actor: ThreadActor,
    pub thread: ThreadFacts,
    pub is_thread_owner: bool,
    pub is_member: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadWriteAction {
    Send,
    React,
    Pin,
    Edit,
    Delete,
}

/// What somebody wants to change; of `name` and the like only that they are to change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThreadPatch {
    pub name: bool,
    pub archived: Option<bool>,
    pub auto_archive_duration: bool,
    pub locked: Option<bool>,
    pub invitable: bool,
    pub rate_limit_per_user: bool,
    pub flags: Option<u32>,
    pub applied_tags: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadCreateKind {
    FromMessage,
    Public,
    Private,
    ForumPost,
}

type Verdict = Result<(), ThreadDenial>;

fn need(holds: bool, otherwise: ThreadDenial) -> Verdict {
    if holds {
        Ok(())
    } else {
        Err(otherwise)
    }
}

pub fn is_thread_moderator(permissions: Permissions, is_owner: bool, timed_out: bool) -> bool {
    is_owner || permissions.has(Permissions::ADMINISTRATOR) || (!timed_out && permissions.has(Permissions::MANAGE_THREADS))
}

fn is_communication_blocked(actor: ThreadActor) -> bool {
    actor.timed_out && !actor.is_owner && !actor.permissions.has(Permissions::ADMINISTRATOR)
}

fn may_talk(actor: ThreadActor) -> Verdict {
    need(!is_communication_blocked(actor), codes::COMMUNICATION_DISABLED)
}

fn is_moderator(actor: ThreadActor) -> bool {
    is_thread_moderator(with_implicit_thread_bits(actor.permissions), actor.is_owner, actor.timed_out)
}

pub fn can_view_thread(ctx: ThreadActorContext) -> Verdict {
    let may = with_implicit_thread_bits(ctx.actor.permissions);
    need(ctx.actor.is_owner || may.has(Permissions::VIEW_CHANNEL), codes::MISSING_ACCESS)?;
    let hidden = ctx.thread.kind == channel_types::PRIVATE_THREAD && !ctx.is_member && !is_moderator(ctx.actor);
    need(!hidden, codes::MISSING_ACCESS)
}

pub fn thread_write_block(action: ThreadWriteAction, ctx: ThreadActorContext) -> Verdict {
    if action == ThreadWriteAction::Delete {
        return Ok(());
    }
    may_talk(ctx.actor)?;
    need(action == ThreadWriteAction::Send || !ctx.thread.archived, codes::THREAD_ARCHIVED)?;
    need(!ctx.thread.locked || is_moderator(ctx.actor), codes::THREAD_LOCKED)
}

pub fn can_unarchive(ctx: ThreadActorContext) -> Verdict {
    may_talk(ctx.actor)?;
    if is_moderator(ctx.actor) {
        return Ok(());
    }
    need(!ctx.thread.locked, codes::THREAD_LOCKED)?;
    need(ctx.is_member || ctx.is_thread_owner, codes::MISSING_PERMISSIONS)
}

pub fn thread_patch_requirement(patch: ThreadPatch, current_flags: u32, ctx: ThreadActorContext) -> Verdict {
    may_talk(ctx.actor)?;
    let moderator = is_moderator(ctx.actor);
    if patch.archived == Some(false) && ctx.thread.archived {
        can_unarchive(ctx)?;
    }
    let stays_archived = ctx.thread.archived && patch.archived != Some(false);
    let changes_flags = patch.flags.is_some_and(|flags| flags != current_flags);
    let touches_other_fields = patch.name
        || patch.auto_archive_duration
        || patch.locked.is_some()
        || patch.invitable
        || patch.rate_limit_per_user
        || changes_flags
        || patch.applied_tags;
    need(!(stays_archived && touches_other_fields), codes::THREAD_ARCHIVED)?;
    let changes_lock = patch.locked.is_some_and(|locked| locked != ctx.thread.locked);
    let owner_locks = patch.locked == Some(true) && ctx.is_thread_owner;
    need(!changes_lock || moderator || owner_locks, codes::MISSING_PERMISSIONS)?;
    need(!ctx.thread.locked || moderator, codes::THREAD_LOCKED)?;
    let requires_ownership = patch.name
        || patch.auto_archive_duration
        || (patch.archived == Some(true) && !ctx.thread.archived)
        || patch.invitable;
    need(!requires_ownership || moderator || ctx.is_thread_owner, codes::MISSING_PERMISSIONS)?;
    need(!(patch.rate_limit_per_user || changes_flags) || moderator, codes::MISSING_PERMISSIONS)
}

pub fn can_set_tags(ctx: ThreadActorContext, touches_moderated_tag: bool) -> Verdict {
    may_talk(ctx.actor)?;
    let moderator = is_moderator(ctx.actor);
    need(moderator || (ctx.is_thread_owner && !touches_moderated_tag), codes::MISSING_PERMISSIONS)
}

pub fn can_join_thread(ctx: ThreadActorContext) -> Verdict {
    can_view_thread(ctx)?;
    need(!ctx.thread.archived, codes::THREAD_ARCHIVED)?;
    need(!ctx.thread.locked || is_moderator(ctx.actor), codes::THREAD_LOCKED)
}

pub fn can_leave(ctx: ThreadActorContext) -> Verdict {
    need(ctx.is_member, codes::UNKNOWN_THREAD_MEMBER)?;
    need(!ctx.thread.archived, codes::THREAD_ARCHIVED)
}

pub fn can_create_thread(actor: ThreadActor, kind: ThreadCreateKind) -> Verdict {
    if actor.is_owner {
        return Ok(());
    }
    let may = with_implicit_thread_bits(actor.permissions);
    need(may.has(Permissions::VIEW_CHANNEL), codes::MISSING_ACCESS)?;
    may_talk(actor)?;
    let asked = match kind {
        ThreadCreateKind::ForumPost => Permissions::SEND_MESSAGES,
        ThreadCreateKind::FromMessage => Permissions::CREATE_PUBLIC_THREADS | Permissions::READ_MESSAGE_HISTORY,
        ThreadCreateKind::Public => Permissions::CREATE_PUBLIC_THREADS,
        ThreadCreateKind::Private => Permissions::CREATE_PRIVATE_THREADS,
    };
    need(may.has(asked), codes::MISSING_PERMISSIONS)
}

// ---- the present user in a channel or thread ----

fn get_parent_actor(parent: &Channel) -> ThreadActor {
    let user_id = session().user_id();
    let guild = parent.guild_id.and_then(|id| guilds().get_guild(id));
    let member = parent.guild_id.zip(user_id).and_then(|(guild, user)| guild_members().get_member(guild, user));
    ThreadActor {
        permissions: with_implicit_thread_bits(permission().get_channel_permissions(parent.id).unwrap_or_default()),
        is_owner: guild.is_some_and(|guild| Some(guild.owner_id) == user_id),
        timed_out: member.is_some_and(|member| member.is_timed_out()),
    }
}

fn parent_of(thread: &Channel) -> Option<Rc<Channel>> {
    channels().get_channel(thread.parent_id?)
}

pub fn get_thread_actor_context(thread: &Channel) -> Option<ThreadActorContext> {
    let actor = get_parent_actor(&*parent_of(thread)?);
    let metadata = thread.thread_metadata();
    Some(ThreadActorContext {
        actor,
        thread: ThreadFacts {
            kind: thread.kind,
            archived: thread.is_archived(),
            locked: thread.is_locked(),
            invitable: metadata.is_none_or(|metadata| metadata.invitable.or(true)),
        },
        is_thread_owner: thread.owner_id.is_some() && thread.owner_id == session().user_id(),
        is_member: thread_memberships().is_member(thread.id),
    })
}

pub fn is_moderator_of_parent(parent: &Channel) -> bool {
    is_moderator(get_parent_actor(parent))
}

pub fn is_thread_moderator_for(thread: &Channel) -> bool {
    parent_of(thread).is_some_and(|parent| is_moderator_of_parent(&parent))
}

fn allows(thread: &Channel, rule: impl FnOnce(ThreadActorContext) -> Verdict) -> bool {
    get_thread_actor_context(thread).is_some_and(|ctx| rule(ctx).is_ok())
}

pub fn can_view_thread_channel(thread: &Channel) -> bool {
    allows(thread, can_view_thread)
}

pub fn can_create_thread_in(parent: &Channel, kind: ThreadCreateKind) -> bool {
    // Relay has no private threads.
    kind != ThreadCreateKind::Private && can_create_thread(get_parent_actor(parent), kind).is_ok()
}

pub fn can_start_thread_in(parent: &Channel) -> bool {
    thread_guilds().is_active(parent.guild_id)
        && TEXT_THREAD_PARENT_CHANNEL_TYPES.contains(&parent.kind)
        && can_create_thread_in(parent, ThreadCreateKind::Public)
}

pub fn can_write_in_thread(thread: &Channel, action: ThreadWriteAction) -> bool {
    allows(thread, |ctx| thread_write_block(action, ctx))
}

pub fn can_patch_thread(thread: &Channel, patch: ThreadPatch) -> bool {
    allows(thread, |ctx| thread_patch_requirement(patch, thread.flags(), ctx))
}

/// Only its owner and channel managers can open a Relay thread again.
pub fn can_unarchive_thread(thread: &Channel) -> bool {
    get_thread_actor_context(thread)
        .is_some_and(|ctx| can_unarchive(ctx).is_ok() && (ctx.is_thread_owner || is_thread_moderator_for(thread)))
}

pub fn can_join_thread_channel(thread: &Channel) -> bool {
    allows(thread, can_join_thread)
}

pub fn can_leave_thread_channel(thread: &Channel) -> bool {
    allows(thread, can_leave)
}

/// `SyncedPreferenceGuard.ts`: threads and forums are not told to clients that do not know them.
pub fn is_sync_excluded_channel_id(channel_id: Option<Id>) -> bool {
    use base::constants::thread_constants::THREAD_FEATURE_CHANNEL_TYPES;
    channel_id
        .and_then(|id| channels().get_channel(id))
        .is_some_and(|channel| THREAD_FEATURE_CHANNEL_TYPES.contains(&channel.kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn context(permissions: Permissions) -> ThreadActorContext {
        ThreadActorContext {
            actor: ThreadActor { permissions, is_owner: false, timed_out: false },
            thread: ThreadFacts { kind: channel_types::PUBLIC_THREAD, archived: false, locked: false, invitable: true },
            is_thread_owner: false,
            is_member: false,
        }
    }

    #[test]
    fn the_owner_of_a_thread_may_lock_but_not_unlock() {
        let mut ctx = context(Permissions::VIEW_CHANNEL);
        let lock = |locked| ThreadPatch { locked: Some(locked), ..Default::default() };
        assert_eq!(thread_patch_requirement(lock(true), 0, ctx), Err(codes::MISSING_PERMISSIONS));
        ctx.is_thread_owner = true;
        assert_eq!(thread_patch_requirement(lock(true), 0, ctx), Ok(()));
        ctx.thread.locked = true;
        assert_eq!(thread_patch_requirement(lock(false), 0, ctx), Err(codes::MISSING_PERMISSIONS));
        ctx.actor.permissions = Permissions::MANAGE_THREADS;
        assert_eq!(thread_patch_requirement(lock(false), 0, ctx), Ok(()));
        ctx.actor.timed_out = true;
        assert_eq!(thread_patch_requirement(lock(false), 0, ctx), Err(codes::COMMUNICATION_DISABLED));
    }

    #[test]
    fn an_archived_thread_takes_messages_only() {
        let mut ctx = context(Permissions::VIEW_CHANNEL);
        ctx.thread.archived = true;
        assert_eq!(thread_write_block(ThreadWriteAction::Send, ctx), Ok(()));
        assert_eq!(thread_write_block(ThreadWriteAction::React, ctx), Err(codes::THREAD_ARCHIVED));
        assert_eq!(can_unarchive(ctx), Err(codes::MISSING_PERMISSIONS));
        ctx.is_member = true;
        assert_eq!(can_unarchive(ctx), Ok(()));
        ctx.thread.kind = channel_types::PRIVATE_THREAD;
        ctx.is_member = false;
        assert_eq!(can_view_thread(ctx), Err(codes::MISSING_ACCESS));
    }

    /// The source's own ThreadPermissionCases.json.
    #[test]
    fn as_in_the_cases_of_the_source() {
        let cases: Value = serde_json::from_str(include_str!("../../fixtures/thread_permissions.json")).unwrap();
        for case in cases.as_array().unwrap() {
            let (actor, thread, args) = (&case["actor"], &case["thread"], &case["args"]);
            let is = |of: &Value, name: &str| of[name].as_bool().unwrap_or(false);
            let named = |name: &Value| Permissions::NAMED.iter().find(|(known, _)| *known == name).unwrap().1;
            let ctx = ThreadActorContext {
                actor: ThreadActor {
                    permissions: actor["perms"].as_array().unwrap().iter().map(named).fold(Default::default(), |all, one| all | one),
                    is_owner: is(actor, "isOwner"),
                    timed_out: is(actor, "timedOut"),
                },
                thread: ThreadFacts {
                    kind: thread["type"].as_u64().unwrap_or(11) as u32,
                    archived: is(thread, "archived"),
                    locked: is(thread, "locked"),
                    invitable: thread["invitable"].as_bool().unwrap_or(true),
                },
                is_thread_owner: is(actor, "isThreadOwner"),
                is_member: is(actor, "isMember"),
            };
            let answer = match case["fn"].as_str().unwrap() {
                "canViewThread" => can_view_thread(ctx),
                "threadWriteBlock" => {
                    let action = match args["action"].as_str().unwrap() {
                        "send" => ThreadWriteAction::Send,
                        "react" => ThreadWriteAction::React,
                        "pin" => ThreadWriteAction::Pin,
                        "edit" => ThreadWriteAction::Edit,
                        _ => ThreadWriteAction::Delete,
                    };
                    thread_write_block(action, ctx)
                }
                "canUnarchive" => can_unarchive(ctx),
                "threadPatchRequirement" => {
                    let (patch, has) = (&args["patch"], |name: &str| args["patch"].get(name).is_some());
                    let patch = ThreadPatch {
                        name: has("name"),
                        archived: patch["archived"].as_bool(),
                        auto_archive_duration: has("auto_archive_duration"),
                        locked: patch["locked"].as_bool(),
                        invitable: has("invitable"),
                        rate_limit_per_user: has("rate_limit_per_user"),
                        flags: patch["flags"].as_u64().map(|flags| flags as u32),
                        applied_tags: has("applied_tags"),
                    };
                    thread_patch_requirement(patch, args["currentFlags"].as_u64().unwrap_or(0) as u32, ctx)
                }
                "canSetTags" => can_set_tags(ctx, is(args, "touchesModeratedTag")),
                "canJoinThread" => can_join_thread(ctx),
                "canLeave" => can_leave(ctx),
                "canCreateThread" => {
                    let kind = match args["kind"].as_str().unwrap() {
                        "from_message" => ThreadCreateKind::FromMessage,
                        "public" => ThreadCreateKind::Public,
                        "private" => ThreadCreateKind::Private,
                        _ => ThreadCreateKind::ForumPost,
                    };
                    can_create_thread(ctx.actor, kind)
                }
                // Asked by the server alone, or a thread option that Relay does not offer.
                "canRemoveThreadMember" | "isThreadModerator" | "canAddThreadMember" | "canDeleteThread" | "canListArchivedThreads" => continue,
                other => panic!("{other}"),
            };
            assert_eq!(answer.err(), case["expect"].as_str(), "{}", case["name"]);
        }
    }
}
