// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/Guilds.ts

#[allow(unused_imports)]
use crate::guild::pending::*;
use crate::guild::guild::{Guild, Roles};
use crate::guild::guild_role::GuildRole;
use base::{wire, Id};
use host::gateway::event;
use rx::ObsMap;
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Default)]
pub struct GuildsStore {
    guilds: ObsMap<Id, Rc<Guild>>,
}

impl GuildsStore {
    pub fn get_guild(&self, guild_id: Id) -> Option<Rc<Guild>> {
        self.guilds.get(&guild_id)
    }

    pub fn get_guild_ids(&self) -> Vec<Id> {
        self.guilds.keys()
    }

    /// In the order the server gave them. The source leaves `@everyone` out unless asked for it.
    pub fn get_guild_roles(&self, guild_id: Id, include_everyone: bool) -> Vec<Rc<GuildRole>> {
        let Some(guild) = self.get_guild(guild_id) else { return Vec::new() };
        guild.roles.values().filter(|role| include_everyone || role.id != guild_id).cloned().collect()
    }

    pub fn get_guild_role(&self, guild_id: Id, role_id: Id) -> Option<Rc<GuildRole>> {
        self.get_guild(guild_id)?.role(role_id)
    }

    pub fn get_guilds(&self) -> Vec<Rc<Guild>> {
        self.guilds.values()
    }

    pub fn get_owned_guilds(&self, user_id: Id) -> Vec<Rc<Guild>> {
        self.guilds.with_all(|guilds| guilds.values().filter(|guild| guild.owner_id == user_id).cloned().collect())
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        let stale = rx::untracked(|| crate::initialization().is_stale());
        self.ready(guilds, stale);
    }

    /// What was known is kept only when it is `stale`: shown from before while the connection comes back.
    fn ready(&self, guilds: &[wire::GuildReady], stale: bool) {
        let here = |guild: &&wire::GuildReady| !guild.unavailable.or(false);
        rx::batch(|| {
            if !stale {
                let new = guilds.iter().filter(here).map(|guild| (guild.id, Rc::new(Guild::from_ready(guild))));
                self.guilds.replace(new.collect::<Vec<_>>());
                return;
            }
            let incoming: HashSet<Id> = guilds.iter().filter(here).map(|guild| guild.id).collect();
            for id in rx::untracked(|| self.guilds.keys()) {
                if !incoming.contains(&id) {
                    self.guilds.remove(&id);
                }
            }
            for guild in guilds.iter().filter(here) {
                self.guilds.insert(guild.id, Rc::new(Guild::from_ready(guild)));
            }
        });
    }

    pub fn hydrate_from_snapshot(&self, guilds: &[wire::GuildReady]) {
        self.handle_gateway_ready(guilds);
    }

    pub fn handle_guild_create(&self, guild: &wire::GuildReady) {
        if !guild.unavailable.or(false) {
            self.guilds.insert(guild.id, Rc::new(Guild::from_ready(guild)));
        }
    }

    pub fn handle_guild_update(&self, guild: &wire::Guild) {
        let Some(was) = rx::untracked(|| self.get_guild(guild.id)) else { return };
        let new = Guild::new(guild);
        let joined_at = new.joined_at.or(was.joined_at);
        self.guilds.insert(guild.id, Rc::new(Guild { joined_at, visiting: was.visiting, roles: was.roles.clone(), ..new }));
    }

    pub fn handle_guild_delete(&self, event: &event::GuildDelete) {
        self.guilds.remove(&event.id);
        if !event.unavailable && shown_guild() == Some(event.id) {
            crate::slots::NAVIGATE.call("/channels/@me".into());
        }
    }

    fn update_guild_with_roles(&self, guild_id: Id, role_updater: impl FnOnce(&mut Roles)) {
        let Some(guild) = rx::untracked(|| self.get_guild(guild_id)) else { return };
        let mut roles = (*guild.roles).clone();
        role_updater(&mut roles);
        self.guilds.insert(guild_id, Rc::new(guild.with_roles(roles)));
    }

    pub fn handle_guild_role_create(&self, event: &event::GuildRole) {
        self.set_roles(event.guild_id, std::slice::from_ref(&event.role));
    }

    pub fn handle_guild_role_delete(&self, event: &event::GuildRoleDelete) {
        self.update_guild_with_roles(event.guild_id, |roles| {
            roles.shift_remove(&event.role_id);
        });
    }

    pub fn handle_guild_role_update(&self, event: &event::GuildRole) {
        self.set_roles(event.guild_id, std::slice::from_ref(&event.role));
    }

    pub fn handle_guild_role_update_bulk(&self, event: &event::GuildRoles) {
        self.set_roles(event.guild_id, &event.roles);
    }

    fn set_roles(&self, guild_id: Id, new: &[wire::Role]) {
        self.update_guild_with_roles(guild_id, |roles| {
            for role in new {
                roles.insert(role.id, Rc::new(GuildRole::new(guild_id, role)));
            }
        });
    }
}

/// The community in the address of the page, `/channels/<id>/...`.
fn shown_guild() -> Option<Id> {
    #[cfg(target_arch = "wasm32")]
    {
        let path = view::dom::window().location().pathname().ok()?;
        let id = Id::parse(path.strip_prefix("/channels/")?.split('/').next()?)?;
        id.is_snowflake().then_some(id)
    }
    #[cfg(not(target_arch = "wasm32"))]
    None
}

rx::store!(pub fn guilds() -> GuildsStore = GuildsStore::default(););

#[cfg(test)]
mod tests {
    use super::*;
    use base::Permissions;

    fn ready(json: serde_json::Value) -> Vec<wire::GuildReady> {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn follows_the_server() {
        let store = GuildsStore::default();
        let guilds = ready(serde_json::json!([
            {"id": "7", "properties": {"id": "7", "name": "Seven", "owner_id": "1"}, "roles": [{"id": "7"}, {"id": "9", "position": 1}],
                "joined_at": "2024-01-02T00:00:00.000Z"},
            {"id": "5", "properties": {"id": "5", "name": "Five", "owner_id": "2"}, "roles": []},
            {"id": "6", "properties": {"id": "6"}, "unavailable": true},
        ]));
        store.ready(&guilds, false);
        assert_eq!(store.get_guild_ids(), [Id(7), Id(5)]);
        assert_eq!(store.get_guild_roles(Id(7), false).len(), 1);
        assert_eq!(store.get_owned_guilds(Id(2)).len(), 1);
        let before = store.get_guild(Id(7)).unwrap();

        // An update names no roles and no day of joining: both stay.
        store.handle_guild_update(&serde_json::from_str(r#"{"id":"7","name":"New"}"#).unwrap());
        let guild = store.get_guild(Id(7)).unwrap();
        assert_eq!((guild.name.as_str(), guild.joined_at, guild.roles.len()), ("New", before.joined_at, 2));

        let event: event::GuildRole = serde_json::from_str(r#"{"guild_id":"7","role":{"id":"9","permissions":"2"}}"#).unwrap();
        store.handle_guild_role_update(&event);
        let role = store.get_guild_role(Id(7), Id(9)).unwrap();
        assert_eq!((role.permissions, role.position), (Permissions::KICK_MEMBERS, 0), "a role is replaced as a whole");
        store.handle_guild_role_delete(&event::GuildRoleDelete { guild_id: Id(7), role_id: Id(9) });
        assert!(store.get_guild_role(Id(7), Id(9)).is_none());

        store.ready(&guilds[1..], true);
        assert_eq!(store.get_guild_ids(), [Id(5)]);
    }
}
