// SPDX-License-Identifier: AGPL-3.0-or-later
// From packages/constants/src/SelfAssignableRoleRules.ts

//! Roles that members may give themselves.

use crate::constants::guild_constants::guild_features::SELF_ASSIGNABLE_ROLES_ENABLED;
use crate::perm::{Permissions as P, Rank};
use crate::Id;
use std::collections::HashSet;

const BLOCKED: P = P::of(&[
    P::KICK_MEMBERS,
    P::BAN_MEMBERS,
    P::ADMINISTRATOR,
    P::MANAGE_CHANNELS,
    P::MANAGE_GUILD,
    P::VIEW_AUDIT_LOG,
    P::MANAGE_MESSAGES,
    P::MENTION_EVERYONE,
    P::MUTE_MEMBERS,
    P::DEAFEN_MEMBERS,
    P::MOVE_MEMBERS,
    P::MANAGE_NICKNAMES,
    P::MANAGE_ROLES,
    P::MANAGE_WEBHOOKS,
    P::MANAGE_EXPRESSIONS,
    P::MODERATE_MEMBERS,
    P::PIN_MESSAGES,
    P::BYPASS_SLOWMODE,
    P::MODERATE_STAGE,
    P::PRIORITY_SPEAKER,
    P::CREATE_EXPRESSIONS,
    P::UPDATE_RTC_REGION,
    P::MANAGE_THREADS,
]);
const MODERATES: P = P::of(&[
    P::ADMINISTRATOR,
    P::KICK_MEMBERS,
    P::BAN_MEMBERS,
    P::MODERATE_MEMBERS,
    P::MANAGE_NICKNAMES,
    P::MANAGE_ROLES,
]);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role {
    pub rank: Rank,
    pub permissions: P,
}

/// Why a role cannot be offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    ElevatedPermissions,
    AboveModeratorRoles,
}

/// `SelfAssignableRoleContext`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    lowest_moderator: Option<Rank>,
    blocked_by_overwrites: HashSet<Id>,
}

impl Context {
    /// `overwrites`: the roles of all channel rules with what they allow there.
    pub fn new(
        roles: impl IntoIterator<Item = Role>,
        everyone: Id,
        overwrites: impl IntoIterator<Item = (Id, P)>,
    ) -> Self {
        let moderators =
            roles.into_iter().filter(|role| role.rank.id != everyone && role.permissions.has_any(MODERATES));
        Self {
            lowest_moderator: moderators.map(|role| role.rank).reduce(
                |low, next| {
                    if next.is_above(low) {
                        low
                    } else {
                        next
                    }
                },
            ),
            blocked_by_overwrites: overwrites
                .into_iter()
                .filter(|(_, allow)| allow.has_any(BLOCKED))
                .map(|(id, _)| id)
                .collect(),
        }
    }

    /// `getSelfAssignableRoleBlock`
    pub fn block(&self, role: &Role) -> Option<Block> {
        if role.permissions.has_any(BLOCKED) || self.blocked_by_overwrites.contains(&role.rank.id) {
            return Some(Block::ElevatedPermissions);
        }
        self.lowest_moderator.filter(|low| !low.is_above(role.rank)).map(|_| Block::AboveModeratorRoles)
    }
}

pub fn holds_role_outside(member: &[Id], excluded: &HashSet<Id>) -> bool {
    member.iter().any(|role| !excluded.contains(role))
}

/// `guildOffersSelfAssignableRoles`
pub fn offered<'a>(features: impl IntoIterator<Item = &'a str>) -> bool {
    features.into_iter().any(|feature| feature == SELF_ASSIGNABLE_ROLES_ENABLED)
}

pub fn can_use_section(required: &[Id], member: Option<&[Id]>) -> bool {
    required.is_empty() || member.is_some_and(|has| required.iter().any(|role| has.contains(role)))
}

/// What happens when somebody picks `role` in a section. `Ok`: the roles it takes the place of; `Err`: the most
/// roles the section allows.
pub fn pick(section: &[Id], most: Option<u32>, role: Id, has: impl Fn(Id) -> bool) -> Result<Vec<Id>, u32> {
    let others: Vec<Id> = section.iter().copied().filter(|id| *id != role && has(*id)).collect();
    match most {
        Some(1) => Ok(others),
        Some(most) if !has(role) && others.len() >= most as usize => Err(most),
        _ => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: u64, position: i64, permissions: P) -> Role {
        Role { rank: Rank { id: Id(id), position }, permissions }
    }

    #[test]
    fn roles_below_moderators_without_power() {
        let roles = [role(1, 0, P::ADMINISTRATOR), role(5, 5, P::KICK_MEMBERS), role(6, 7, P::MANAGE_ROLES)];
        let rules = Context::new(roles, Id(1), [(Id(9), P::MANAGE_MESSAGES), (Id(8), P::SEND_MESSAGES)]);
        assert_eq!(rules.block(&role(8, 4, P::SEND_MESSAGES)), None);
        assert_eq!(rules.block(&role(9, 4, P::SEND_MESSAGES)), Some(Block::ElevatedPermissions));
        assert_eq!(rules.block(&role(7, 4, P::MANAGE_THREADS)), Some(Block::ElevatedPermissions));
        assert_eq!(rules.block(&role(7, 6, P::default())), Some(Block::AboveModeratorRoles));
        // At the same height the older role stands above.
        assert_eq!(rules.block(&role(4, 5, P::default())), Some(Block::AboveModeratorRoles));
        assert_eq!(rules.block(&role(7, 5, P::default())), None);
        assert_eq!(rules.block(&role(5, 5, P::default())), Some(Block::AboveModeratorRoles));
    }

    #[test]
    fn picking() {
        let section = [Id(1), Id(2), Id(3)];
        let has = |id| id == Id(1) || id == Id(2);
        assert_eq!(pick(&section, Some(1), Id(3), has), Ok(vec![Id(1), Id(2)]));
        assert_eq!(pick(&section, Some(2), Id(3), has), Err(2));
        assert_eq!(pick(&section, Some(2), Id(1), has), Ok(vec![]));
        assert_eq!(pick(&section, None, Id(3), has), Ok(vec![]));
        assert!(
            can_use_section(&[], None) && !can_use_section(&[Id(1)], None) && can_use_section(&[Id(1)], Some(&[Id(1)]))
        );
    }
}
