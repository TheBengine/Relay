// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/utils/GuildRoleOrderUtils.ts

use base::Id;
use indexmap::IndexSet;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RolePositionPayloadItem {
    pub id: Id,
    pub position: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RoleHoistPositionPayloadItem {
    pub id: Id,
    pub hoist_position: usize,
}

fn normalised(guild_id: Id, ordered_role_ids: &[Id]) -> IndexSet<Id> {
    ordered_role_ids.iter().copied().filter(|id| *id != guild_id).collect()
}

pub fn create_submittable_role_order_ids(
    guild_id: Id,
    ordered_role_ids: &[Id],
    is_role_locked: impl Fn(Id) -> bool,
) -> Vec<Id> {
    normalised(guild_id, ordered_role_ids).into_iter().filter(|id| !is_role_locked(*id)).collect()
}

pub fn create_role_order_payload(guild_id: Id, ordered_role_ids: &[Id]) -> Vec<RolePositionPayloadItem> {
    let ids = normalised(guild_id, ordered_role_ids);
    let count = ids.len();
    ids.into_iter().enumerate().map(|(index, id)| RolePositionPayloadItem { id, position: count - index }).collect()
}

pub fn create_role_hoist_order_payload(guild_id: Id, ordered_role_ids: &[Id]) -> Vec<RoleHoistPositionPayloadItem> {
    let ids = normalised(guild_id, ordered_role_ids);
    let count = ids.len();
    ids.into_iter().enumerate().map(|(index, id)| RoleHoistPositionPayloadItem { id, hoist_position: count - index }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_without_everyone_and_repeats() {
        let payload = create_role_order_payload(Id(1), &[Id(5), Id(1), Id(5), Id(3)]);
        assert_eq!(payload.iter().map(|item| (item.id.0, item.position)).collect::<Vec<_>>(), [(5, 2), (3, 1)]);
        assert_eq!(create_submittable_role_order_ids(Id(1), &[Id(5), Id(3)], |id| id == Id(5)), [Id(3)]);
    }
}
