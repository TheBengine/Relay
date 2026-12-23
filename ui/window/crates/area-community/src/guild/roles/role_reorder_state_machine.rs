// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/RoleReorderStateMachine.ts. The place above the
// first role is left out: nothing in the source drops there.

use super::role_move_operation::Movable;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RoleReorderAccess {
    pub can_manage_roles: bool,
    pub is_guild_owner: bool,
}

/// Where the line is drawn, and whether the role may be dropped there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RoleReorder {
    pub after: bool,
    pub is_allowed: bool,
}

pub fn can_role_drop(item: &Movable, access: RoleReorderAccess) -> bool {
    access.can_manage_roles && !item.is_everyone && (!item.is_locked || access.is_guild_owner)
}

/// `y`: the pointer's place; `top` and `height`: the row's. Only the last row can have something below it.
pub fn resolve_role_reorder(item: &Movable, target: &Movable, is_last: bool, access: RoleReorderAccess, y: f64, top: f64, height: f64) -> Option<RoleReorder> {
    if height <= 0.0 {
        return None;
    }
    let lower_half = (y - top).clamp(0.0, height) >= height / 2.0;
    let after = is_last && !target.is_everyone && lower_half;
    let above_locked = !after && target.is_locked && !target.is_everyone && !access.is_guild_owner;
    Some(RoleReorder { after, is_allowed: can_role_drop(item, access) && item.id != target.id && !above_locked })
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::Id;

    #[test]
    fn the_last_row_takes_roles_below_it() {
        let role = |id, is_locked| Movable { id: Id(id), is_everyone: false, is_locked };
        let access = RoleReorderAccess { can_manage_roles: true, is_guild_owner: false };
        let at = |target: &Movable, last, y| resolve_role_reorder(&role(1, false), target, last, access, y, 10.0, 20.0);
        assert_eq!(at(&role(2, false), true, 25.0), Some(RoleReorder { after: true, is_allowed: true }));
        assert_eq!(at(&role(2, false), false, 25.0), Some(RoleReorder { after: false, is_allowed: true }));
        assert_eq!(at(&role(2, true), false, 12.0), Some(RoleReorder { after: false, is_allowed: false }));
        assert_eq!(at(&role(1, false), false, 12.0), Some(RoleReorder { after: false, is_allowed: false }));
    }
}
