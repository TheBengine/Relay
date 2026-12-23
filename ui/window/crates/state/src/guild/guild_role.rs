// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/models/GuildRole.ts

use base::perm::Rank;
use base::wire::{self, Field};
use base::{Id, Permissions, Str};

#[derive(Clone, Debug, PartialEq)]
pub struct GuildRole {
    pub id: Id,
    pub guild_id: Id,
    pub name: Str,
    /// 0: no colour of its own.
    pub color: u32,
    pub position: i32,
    pub hoist_position: Option<i32>,
    pub permissions: Permissions,
    pub hoist: bool,
    pub mentionable: bool,
    pub icon: Option<Str>,
    pub unicode_emoji: Option<Str>,
}

impl GuildRole {
    pub fn new(guild_id: Id, role: &wire::Role) -> Self {
        let name = role.name.or(Str::EMPTY);
        crate::theme::script_font_loader::note_text(&name);
        Self {
            id: role.id,
            guild_id,
            name,
            color: role.color.or(0),
            position: role.position.or(0),
            hoist_position: role.hoist_position.cloned(),
            permissions: role.permissions.or(Permissions::NONE),
            hoist: role.hoist.or(false),
            mentionable: role.mentionable.or(false),
            icon: role.icon.cloned(),
            unicode_emoji: role.unicode_emoji.cloned(),
        }
    }

    pub fn with_updates(&self, updates: &wire::Role) -> Self {
        Self {
            id: self.id,
            guild_id: self.guild_id,
            name: updates.name.or(self.name.clone()),
            color: updates.color.or(self.color),
            position: updates.position.or(self.position),
            hoist_position: updates.hoist_position.over(self.hoist_position),
            permissions: updates.permissions.or(self.permissions),
            hoist: updates.hoist.or(self.hoist),
            mentionable: updates.mentionable.or(self.mentionable),
            icon: updates.icon.over(self.icon.clone()),
            unicode_emoji: updates.unicode_emoji.over(self.unicode_emoji.clone()),
        }
    }

    pub fn effective_hoist_position(&self) -> i32 {
        self.hoist_position.unwrap_or(self.position)
    }

    pub fn is_everyone(&self) -> bool {
        self.id == self.guild_id
    }

    pub fn rank(&self) -> Rank {
        Rank { id: self.id, position: self.position.into() }
    }

    pub fn to_wire(&self) -> wire::Role {
        wire::Role {
            id: self.id,
            name: Field::Is(self.name.clone()),
            color: Field::Is(self.color),
            position: Field::Is(self.position),
            hoist_position: self.hoist_position.into(),
            permissions: Field::Is(self.permissions),
            hoist: Field::Is(self.hoist),
            mentionable: Field::Is(self.mentionable),
            icon: self.icon.clone().into(),
            unicode_emoji: self.unicode_emoji.clone().into(),
        }
    }
}
