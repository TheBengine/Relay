// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/state/GuildBadgeDefinitions.ts

//! Badges that the makers of a server give to communities. Relay has none: its answers name no version of them, and
//! then the source shows none and asks for none. What remains is that answer.

use base::Str;

#[derive(Clone, Debug, PartialEq)]
pub struct InstanceGuildBadge {
    pub id: Str,
    pub name: Str,
    pub description: Option<Str>,
    pub asset_url: Str,
    pub href: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedGuildBadges {
    pub badges: Vec<InstanceGuildBadge>,
    pub settled: bool,
}

#[derive(Default)]
pub struct GuildBadgeDefinitionsStore {}

impl GuildBadgeDefinitionsStore {
    pub fn active_version(&self) -> Option<Str> {
        None
    }

    pub fn resolve(&self, _ids: &[Str]) -> ResolvedGuildBadges {
        ResolvedGuildBadges { badges: Vec::new(), settled: true }
    }

    /// Drop the answer when the badges are not shown any more.
    pub fn retain(&self, _ids: &[Str]) -> impl FnOnce() {
        || ()
    }

    pub fn request(&self, _ids: &[Str]) {}
}

rx::store!(pub fn guild_badge_definitions() -> GuildBadgeDefinitionsStore = GuildBadgeDefinitionsStore::default(););
