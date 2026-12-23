// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/ThreadPermissionUtils.ts and ThreadConstants.ts

//! Who may do what in a thread. `Err` holds the server's code for the refusal.
//! `threadViewPermissions` and `withImplicitThreadBits` are in [`crate::perm`].

use crate::constants::api_error_codes::api_error_codes::{
    COMMUNICATION_DISABLED, MISSING_ACCESS, MISSING_PERMISSIONS, THREAD_ARCHIVED, THREAD_LOCKED, UNKNOWN_THREAD_MEMBER,
};
use crate::constants::channel_constants::channel_types::{
    ANNOUNCEMENT_THREAD, GUILD_ANNOUNCEMENT, PRIVATE_THREAD, PUBLIC_THREAD,
};
use crate::perm::{thread_view, with_implicit_thread_bits, Permissions};

/// The kind of a public thread in a channel of this kind.
pub fn public_thread_type_for(parent_type: u32) -> u32 {
    if parent_type == GUILD_ANNOUNCEMENT { ANNOUNCEMENT_THREAD } else { PUBLIC_THREAD }
}

pub type Allowed = Result<(), &'static str>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Actor {
    /// In the channel of the thread.
    pub permissions: Permissions,
    /// Of the community.
    pub is_owner: bool,
    pub timed_out: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Context {
    pub actor: Actor,
    pub kind: u32,
    pub archived: bool,
    pub locked: bool,
    pub invitable: bool,
    pub is_thread_owner: bool,
    pub is_member: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    Send,
    React,
    Pin,
    Edit,
    Delete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Create {
    FromMessage,
    Public,
    Private,
    ForumPost,
}

/// What a change to a thread touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Patch {
    pub name: bool,
    pub archived: Option<bool>,
    pub auto_archive_duration: bool,
    pub locked: Option<bool>,
    pub invitable: bool,
    pub rate_limit_per_user: bool,
    pub flags: Option<u32>,
    pub applied_tags: bool,
}

fn needs(met: bool, otherwise: &'static str) -> Allowed {
    met.then_some(()).ok_or(otherwise)
}

pub fn is_moderator(actor: &Actor) -> bool {
    let may = with_implicit_thread_bits(actor.permissions);
    actor.is_owner || may.has(Permissions::ADMINISTRATOR) || !actor.timed_out && may.has(Permissions::MANAGE_THREADS)
}

/// Being timed out stops everybody but the owner and administrators.
fn may_communicate(actor: &Actor) -> Allowed {
    let exempt = actor.is_owner || actor.permissions.has(Permissions::ADMINISTRATOR);
    needs(!actor.timed_out || exempt, COMMUNICATION_DISABLED)
}

pub fn can_view(on: &Context) -> Allowed {
    let may = with_implicit_thread_bits(on.actor.permissions);
    needs(on.actor.is_owner || may.has(Permissions::VIEW_CHANNEL), MISSING_ACCESS)?;
    needs(on.kind != PRIVATE_THREAD || on.is_member || is_moderator(&on.actor), MISSING_ACCESS)
}

/// `threadWriteBlock`
pub fn can_write(action: Write, on: &Context) -> Allowed {
    if action == Write::Delete {
        return Ok(());
    }
    may_communicate(&on.actor)?;
    // Sending opens an archived thread again.
    needs(action == Write::Send || !on.archived, THREAD_ARCHIVED)?;
    needs(!on.locked || is_moderator(&on.actor), THREAD_LOCKED)
}

pub fn can_unarchive(on: &Context) -> Allowed {
    may_communicate(&on.actor)?;
    if is_moderator(&on.actor) {
        return Ok(());
    }
    needs(!on.locked, THREAD_LOCKED)?;
    needs(on.is_member || on.is_thread_owner, MISSING_PERMISSIONS)
}

/// `threadPatchRequirement`
pub fn can_patch(patch: &Patch, current_flags: u32, on: &Context) -> Allowed {
    may_communicate(&on.actor)?;
    let moderator = is_moderator(&on.actor);
    if patch.archived == Some(false) && on.archived {
        can_unarchive(on)?;
    }
    let changes_flags = patch.flags.is_some_and(|flags| flags != current_flags);
    let touches_more = patch.name
        || patch.auto_archive_duration
        || patch.locked.is_some()
        || patch.invitable
        || patch.rate_limit_per_user
        || changes_flags
        || patch.applied_tags;
    let stays_archived = on.archived && patch.archived != Some(false);
    needs(!stays_archived || !touches_more, THREAD_ARCHIVED)?;

    let changes_lock = patch.locked.is_some_and(|locked| locked != on.locked);
    let owner_locks = patch.locked == Some(true) && on.is_thread_owner;
    needs(!changes_lock || moderator || owner_locks, MISSING_PERMISSIONS)?;
    needs(!on.locked || moderator, THREAD_LOCKED)?;

    let archives = patch.archived == Some(true) && !on.archived;
    let needs_owner = patch.name || patch.auto_archive_duration || archives || patch.invitable;
    needs(!needs_owner || moderator || on.is_thread_owner, MISSING_PERMISSIONS)?;
    needs(!(patch.rate_limit_per_user || changes_flags) || moderator, MISSING_PERMISSIONS)
}

pub fn can_set_tags(on: &Context, touches_moderated_tag: bool) -> Allowed {
    may_communicate(&on.actor)?;
    let moderator = is_moderator(&on.actor);
    needs(moderator || on.is_thread_owner && !touches_moderated_tag, MISSING_PERMISSIONS)
}

pub fn can_join(on: &Context) -> Allowed {
    can_view(on)?;
    needs(!on.archived, THREAD_ARCHIVED)?;
    needs(!on.locked || is_moderator(&on.actor), THREAD_LOCKED)
}

pub fn can_add_member(on: &Context, target_views_parent: bool, target_is_moderator: bool) -> Allowed {
    may_communicate(&on.actor)?;
    needs(!on.archived, THREAD_ARCHIVED)?;
    let moderator = is_moderator(&on.actor);
    needs(!on.locked || moderator, THREAD_LOCKED)?;
    needs(thread_view(on.actor.permissions).has(Permissions::SEND_MESSAGES), MISSING_PERMISSIONS)?;
    let closed = on.kind == PRIVATE_THREAD && !on.invitable;
    needs(!closed || moderator || target_is_moderator, MISSING_PERMISSIONS)?;
    needs(target_views_parent, MISSING_ACCESS)
}

pub fn can_remove_member(on: &Context) -> Allowed {
    may_communicate(&on.actor)?;
    needs(!on.archived, THREAD_ARCHIVED)?;
    needs(is_moderator(&on.actor) || on.kind == PRIVATE_THREAD && on.is_thread_owner, MISSING_PERMISSIONS)
}

pub fn can_leave(on: &Context) -> Allowed {
    needs(on.is_member, UNKNOWN_THREAD_MEMBER)?;
    needs(!on.archived, THREAD_ARCHIVED)
}

pub fn can_delete(actor: &Actor) -> Allowed {
    may_communicate(actor)?;
    needs(is_moderator(actor), MISSING_PERMISSIONS)
}

pub fn can_create(actor: &Actor, kind: Create) -> Allowed {
    if actor.is_owner {
        return Ok(());
    }
    let may = with_implicit_thread_bits(actor.permissions);
    needs(may.has(Permissions::VIEW_CHANNEL), MISSING_ACCESS)?;
    may_communicate(actor)?;
    let needed = match kind {
        Create::ForumPost => Permissions::SEND_MESSAGES,
        Create::FromMessage => Permissions::CREATE_PUBLIC_THREADS | Permissions::READ_MESSAGE_HISTORY,
        Create::Public => Permissions::CREATE_PUBLIC_THREADS,
        Create::Private => Permissions::CREATE_PRIVATE_THREADS,
    };
    needs(may.has(needed), MISSING_PERMISSIONS)
}

pub fn can_list_archived(actor: &Actor, private: bool) -> Allowed {
    let may = with_implicit_thread_bits(actor.permissions);
    needs(actor.is_owner || may.has(Permissions::READ_MESSAGE_HISTORY), MISSING_PERMISSIONS)?;
    needs(!private || is_moderator(actor), MISSING_PERMISSIONS)
}

/// `publicThreadTypeFor`
pub fn public_kind(parent: u32) -> u32 {
    if parent == GUILD_ANNOUNCEMENT {
        ANNOUNCEMENT_THREAD
    } else {
        PUBLIC_THREAD
    }
}
