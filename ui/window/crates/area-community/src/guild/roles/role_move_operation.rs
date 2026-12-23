// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/modals/guild_tabs/RoleMoveOperation.ts

use base::Id;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Movable {
    pub id: Id,
    pub is_everyone: bool,
    pub is_locked: bool,
}

/// The order after `dragged` was put before or after `target`; `None` when it may not go there or stands there already.
pub fn move_role(roles: &[Movable], dragged: Id, target: Id, after: bool) -> Option<Vec<Id>> {
    let place = |id: Id| roles.iter().position(|role| role.id == id);
    let (from, to) = (place(dragged)?, place(target)?);
    if dragged == target || roles[from].is_everyone || roles[from].is_locked || (roles[to].is_everyone && after) {
        return None;
    }
    let destination = to + usize::from(after);
    let destination = if destination > from { destination - 1 } else { destination };
    if destination == from || (destination < from && roles[destination..from].iter().any(|role| role.is_locked)) {
        return None;
    }
    let mut order: Vec<Id> = roles.iter().map(|role| role.id).filter(|id| *id != dragged).collect();
    order.insert(destination.min(order.len()), dragged);
    Some(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_does_not_pass_a_locked_one() {
        let role = |id, is_locked| Movable { id: Id(id), is_everyone: id == 4, is_locked };
        let roles = [role(1, true), role(2, false), role(3, false), role(4, false)];
        assert_eq!(move_role(&roles, Id(3), Id(2), false), Some(vec![Id(1), Id(3), Id(2), Id(4)]));
        assert_eq!(move_role(&roles, Id(3), Id(1), false), None);
        assert_eq!(move_role(&roles, Id(2), Id(4), false), Some(vec![Id(1), Id(3), Id(2), Id(4)]));
        assert_eq!(move_role(&roles, Id(2), Id(4), true), None);
        assert_eq!(move_role(&roles, Id(2), Id(3), false), None);
        assert_eq!(move_role(&roles, Id(1), Id(3), true), None);
        assert_eq!(move_role(&roles, Id(4), Id(2), false), None);
    }
}
