// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/expressions/models/GuildSticker.ts

use crate::user::avatar_utils::get_sticker_url;
use base::wire::{self, Field};
use base::{Id, Str};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct GuildSticker {
    pub id: Id,
    pub guild_id: Id,
    pub name: Str,
    pub description: Str,
    pub tags: Rc<[Str]>,
    pub animated: bool,
    pub user: Option<wire::User>,
}

impl GuildSticker {
    pub fn new(guild_id: Id, data: &wire::Sticker) -> Self {
        Self {
            id: data.id,
            guild_id,
            name: data.name.clone(),
            description: data.description.cloned().unwrap_or_default(),
            tags: data.tags.cloned().unwrap_or_default().into(),
            animated: data.animated,
            user: data.user.cloned(),
        }
    }

    pub fn url(&self) -> Str {
        get_sticker_url(self.id, self.animated, None, Some(320))
    }

    /// `toJSON`
    pub fn to_wire(&self) -> wire::Sticker {
        wire::Sticker {
            id: self.id,
            name: self.name.clone(),
            description: Field::Is(self.description.clone()),
            tags: Field::Is(self.tags.to_vec()),
            animated: self.animated,
            nsfw: Field::Absent,
            user: self.user.clone().map_or(Field::Absent, Field::Is),
        }
    }
}
