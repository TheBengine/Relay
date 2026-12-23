// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/permissions/state/Permission.ts

#[allow(unused_imports)]
use crate::guild::pending::*;
use crate::channel::channel::Channel;
use crate::guild::guild::Guild;
use crate::permissions::permission_utils::{self, NONE};
use base::perm::thread_view;
use base::{Id, Permissions};
use rx::{Disposer, Obs, ObsMap};
use std::collections::HashSet;
use std::rc::Rc;

/// Where something is to be allowed. A channel, a community, or [`On::either`] of two ids that may be missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Channel(Id),
    Guild(Id),
    Nothing,
}
impl On {
    /// `{channelId, guildId}`: the channel, if there is one.
    pub fn either(channel_id: Option<Id>, guild_id: Option<Id>) -> Self {
        channel_id.map(Self::Channel).or(guild_id.map(Self::Guild)).unwrap_or(Self::Nothing)
    }
}
macro_rules! from {
    ($($ty:ty => $kind:ident,)*) => {$(
        impl From<$ty> for On {
            fn from(on: $ty) -> Self {
                Self::$kind(on.id)
            }
        }
    )*};
}
from! { &Channel => Channel, &Rc<Channel> => Channel, &Guild => Guild, &Rc<Guild> => Guild, }

/// What the present user may do, worked out once for every community and channel.
#[derive(Default)]
pub struct PermissionStore {
    guild_permissions: ObsMap<Id, Permissions>,
    channel_permissions: ObsMap<Id, Permissions>,
    global_version: Obs<u32>,
}

impl PermissionStore {
    pub fn get_channel_permissions(&self, channel_id: Id) -> Option<Permissions> {
        self.channel_permissions.get(&channel_id)
    }

    pub fn get_guild_permissions(&self, guild_id: Id) -> Option<Permissions> {
        self.guild_permissions.get(&guild_id)
    }

    pub fn version(&self) -> u32 {
        self.global_version.get()
    }

    pub fn can(&self, permission: Permissions, context: impl Into<On>) -> bool {
        let may = match context.into() {
            On::Channel(id) => self.channel_permissions.get(&id),
            On::Guild(id) => self.guild_permissions.get(&id),
            On::Nothing => None,
        };
        may.unwrap_or(NONE).has(permission)
    }

    pub fn can_manage_user(&self, permission: Permissions, other_user: Id, guild: &Guild) -> bool {
        if guild.owner_id == other_user {
            return false;
        }
        let Some(me) = crate::users().current_user() else { return false };
        if !self.can(permission, guild) {
            return false;
        }
        let highest = permission_utils::get_highest_role(guild, me.id);
        permission_utils::can_manage_target_user(guild, me.id, highest, other_user)
    }

    pub fn handle_gateway_ready(&self) {
        self.rebuild_permissions();
    }

    pub fn handle_guild(&self) {
        self.rebuild_permissions();
    }

    pub fn handle_guild_member_update(&self, user_id: Id) {
        if rx::untracked(|| crate::users().current_user()).is_some_and(|me| me.id == user_id) {
            self.rebuild_permissions();
        }
    }

    pub fn handle_user_update(&self, user_id: Id) {
        self.handle_guild_member_update(user_id);
    }

    pub fn handle_channel_update(&self, channel_id: Id) {
        self.change(|| {
            let Some(channel) = crate::channels().get_channel(channel_id) else { return };
            let Some(me) = crate::users().current_user() else { return };
            if channel.is_thread() {
                self.set_thread_permissions(&channel);
            } else {
                self.channel_permissions.insert(channel.id, compute(me.id, &channel));
                self.refresh_child_threads(channel.id);
            }
            self.bump_guild_version(channel.guild_id);
        });
    }

    /// Everything read in `run` is read once, and what it writes is told once.
    fn change(&self, run: impl FnOnce()) {
        rx::untracked(|| rx::batch(run));
    }

    fn set_thread_permissions(&self, thread: &Channel) {
        let parent = thread.parent_id.and_then(|id| self.channel_permissions.get(&id));
        self.channel_permissions.insert(thread.id, parent.map_or(NONE, thread_view));
    }

    fn refresh_child_threads(&self, parent_id: Id) {
        for id in crate::channel_threads().get_thread_ids_for_parent(parent_id).iter() {
            if let Some(thread) = crate::channels().get_channel(*id).filter(|thread| thread.is_thread()) {
                self.set_thread_permissions(&thread);
            }
        }
    }

    pub fn handle_channel_delete(&self, channel_id: Id, guild_id: Option<Id>) {
        self.change(|| {
            self.channel_permissions.remove(&channel_id);
            self.bump_guild_version(guild_id);
        });
    }

    pub fn handle_guild_role(&self, guild_id: Id) {
        self.change(|| {
            let Some(me) = crate::users().current_user() else { return };
            let Some(guild) = crate::guilds().get_guild(guild_id) else { return };
            self.guild_permissions.insert(guild_id, compute(me.id, &guild));
            let channels = crate::channels().channels();
            let own = || channels.iter().filter(|channel| channel.guild_id == Some(guild_id));
            for channel in own().filter(|channel| !channel.is_thread()) {
                self.channel_permissions.insert(channel.id, compute(me.id, channel));
            }
            for thread in own().filter(|channel| channel.is_thread()) {
                self.set_thread_permissions(thread);
            }
            self.bump_guild_version(Some(guild_id));
        });
    }

    fn rebuild_permissions(&self) {
        self.change(|| {
            let Some(me) = crate::users().current_user() else {
                self.guild_permissions.clear();
                self.channel_permissions.clear();
                self.bump_global_version();
                return;
            };
            let (guilds, channels) = (crate::guilds().get_guilds(), crate::channels().channels());
            let mut changed = forget(&self.guild_permissions, guilds.iter().map(|guild| guild.id));
            changed |= forget(&self.channel_permissions, channels.iter().map(|channel| channel.id));
            for guild in &guilds {
                changed |= set(&self.guild_permissions, guild.id, compute(me.id, guild));
            }
            for channel in channels.iter().filter(|channel| !channel.is_thread()) {
                let may = if channel.permission_overwrites.is_empty() {
                    channel.guild_id.and_then(|id| self.guild_permissions.get(&id)).unwrap_or(NONE)
                } else {
                    compute(me.id, channel)
                };
                changed |= set(&self.channel_permissions, channel.id, may);
            }
            for thread in channels.iter().filter(|channel| channel.is_thread()) {
                let before = self.channel_permissions.get(&thread.id);
                self.set_thread_permissions(thread);
                changed |= before != self.channel_permissions.get(&thread.id);
            }
            if changed {
                self.bump_global_version();
            }
        });
    }

    fn bump_global_version(&self) {
        self.global_version.update(|version| *version = version.wrapping_add(1));
    }

    fn bump_guild_version(&self, guild_id: Option<Id>) {
        if guild_id.is_some() {
            self.bump_global_version();
        }
    }

    /// Calls at once and whenever a permission may have changed, until the answer is dropped.
    pub fn subscribe(&'static self, callback: impl Fn() + 'static) -> Disposer {
        rx::autorun(move || {
            self.version();
            rx::untracked(&callback);
        })
    }
}

fn compute<'a>(me: Id, context: impl Into<permission_utils::Context<'a>>) -> Permissions {
    permission_utils::compute_permissions(me, context, None, None, true)
}

fn set(map: &ObsMap<Id, Permissions>, id: Id, may: Permissions) -> bool {
    let different = map.get(&id) != Some(may);
    if different {
        map.insert(id, may);
    }
    different
}

/// Removes what is not there any more.
fn forget(map: &ObsMap<Id, Permissions>, there: impl Iterator<Item = Id>) -> bool {
    let there: HashSet<Id> = there.collect();
    let gone: Vec<Id> = map.keys().into_iter().filter(|id| !there.contains(id)).collect();
    gone.iter().for_each(|id| {
        map.remove(id);
    });
    !gone.is_empty()
}

rx::store!(pub fn permission() -> PermissionStore = PermissionStore::default(););
