// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::member::guild_member::GuildMember;
use base::wire;
use base::{Id, Str};
use host::gateway::event::{MemberListGroup, MemberListItem};
use std::cell::OnceCell;
use std::rc::Rc;

/// A person of the list. The same one stays as long as the server says the same of them.
#[derive(Debug)]
pub struct MemberListMember {
    pub user_id: Id,
    pub member: wire::Member,
    materialized: OnceCell<Rc<GuildMember>>,
}

impl MemberListMember {
    /// `None` for a member without a person.
    pub fn new(member: wire::Member) -> Option<Rc<Self>> {
        let user_id = member.user.value()?.id;
        Some(Rc::new(Self { user_id, member, materialized: OnceCell::new() }))
    }

    /// `materializeItemMember`
    pub(super) fn materialize(&self, guild_id: Id) -> Rc<GuildMember> {
        self.materialized.get_or_init(|| Rc::new(GuildMember::with_user_cached(guild_id, &self.member, false))).clone()
    }
}

#[derive(Clone, Debug)]
pub enum MemberListRow {
    Group(MemberListGroup),
    Member { item: Rc<MemberListMember>, presence: Option<Rc<wire::Presence>> },
}

impl MemberListRow {
    /// `None` where the server names neither a heading nor a person.
    pub(crate) fn read(item: &MemberListItem) -> Option<Self> {
        if let Some(group) = item.group.value() {
            return Some(Self::Group(group.clone()));
        }
        let member = item.member.value()?;
        let mut kept = member.clone();
        let presence = std::mem::take(&mut kept.presence).cloned().map(Rc::new);
        Some(Self::Member { item: MemberListMember::new(kept)?, presence })
    }

    /// As the server would write it, for the next start.
    pub(crate) fn write(&self) -> MemberListItem {
        use base::wire::Field;
        match self {
            Self::Group(group) => MemberListItem { group: Field::Is(group.clone()), ..Default::default() },
            Self::Member { item, presence } => {
                let presence = presence.as_deref().cloned().map_or(Field::Absent, Field::Is);
                MemberListItem { member: Field::Is(wire::Member { presence, ..item.member.clone() }), ..Default::default() }
            }
        }
    }

    pub fn user_id(&self) -> Option<Id> {
        match self {
            Self::Group(_) => None,
            Self::Member { item, .. } => Some(item.user_id),
        }
    }

    /// `isEmptyGroupItem`
    pub(super) fn is_empty_group(&self) -> bool {
        matches!(self, Self::Group(group) if group.count == 0)
    }
}

/// A list as it is kept for the next start (`BootStateCodec.ts`).
#[derive(Clone, Debug)]
pub struct BootStateMemberList {
    pub guild_id: Id,
    pub channel_id: Id,
    pub list_id: Str,
    pub groups: Vec<MemberListGroup>,
    pub rows: Vec<(u32, MemberListRow)>,
    pub member_count: u32,
    pub online_count: u32,
}

/// `areMemberIdentitiesEqual`
pub(super) fn are_member_identities_equal(left: &wire::Member, right: &wire::Member) -> bool {
    left.nick == right.nick
        && left.avatar == right.avatar
        && left.banner == right.banner
        && left.accent_color == right.accent_color
        && left.joined_at == right.joined_at
        && left.mute == right.mute
        && left.deaf == right.deaf
        && left.communication_disabled_until == right.communication_disabled_until
        && left.profile_flags == right.profile_flags
        && left.mention_flags == right.mention_flags
        && left.roles == right.roles
        && match (left.user.value(), right.user.value()) {
            (Some(left), Some(right)) => are_member_users_equal(left, right),
            (left, right) => left.is_none() && right.is_none(),
        }
}

fn are_member_users_equal(left: &wire::User, right: &wire::User) -> bool {
    left.id == right.id
        && left.username == right.username
        && left.discriminator == right.discriminator
        && left.global_name == right.global_name
        && left.avatar == right.avatar
        && left.avatar_color == right.avatar_color
        && left.bot == right.bot
        && left.system == right.system
        && left.flags == right.flags
        && left.mention_flags == right.mention_flags
}
