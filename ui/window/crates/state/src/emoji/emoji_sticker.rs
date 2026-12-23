// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/EmojiSticker.ts

use crate::component_bus::STICKER_PICKER_RERENDER;
use crate::expressions::guild_expression_tab_cache::patch_guild_sticker_cache_from_gateway;
use crate::expressions::guild_sticker::GuildSticker;
use crate::{initialization, sticker_picker, Channel};
use base::{wire, Id};
use indexmap::IndexMap;
use rx::Obs;
use std::collections::HashSet;
use std::rc::Rc;

/// The stickers of the communities, the newest first in each.
#[derive(Default)]
pub struct EmojiStickerStore {
    guild_stickers: Obs<IndexMap<Id, Rc<[Rc<GuildSticker>]>>>,
}

rx::store!(pub fn emoji_sticker() -> EmojiStickerStore = EmojiStickerStore::default(););

impl EmojiStickerStore {
    pub fn get_guild_stickers(&self, guild_id: Id) -> Rc<[Rc<GuildSticker>]> {
        self.guild_stickers.with(|guilds| guilds.get(&guild_id).cloned()).unwrap_or_default()
    }

    pub fn get_sticker_by_id(&self, sticker_id: Id) -> Option<Rc<GuildSticker>> {
        self.guild_stickers.with(|guilds| {
            let mut all = guilds.values().flat_map(|stickers| stickers.iter());
            all.find(|sticker| sticker.id == sticker_id).cloned()
        })
    }

    pub fn get_all_stickers(&self) -> Vec<Rc<GuildSticker>> {
        self.guild_stickers.with(|guilds| guilds.values().flat_map(|stickers| stickers.iter().cloned()).collect())
    }

    pub fn search_with_channel(&self, channel: Option<&Channel>, search_term: &str) -> Vec<Rc<GuildSticker>> {
        let mut stickers = self.get_all_stickers();
        if markdown_ast::js::trim(search_term).is_empty() {
            return stickers;
        }
        let term = search_term.to_lowercase();
        stickers.retain(|sticker| {
            let mut texts = [&sticker.name, &sticker.description].into_iter().chain(sticker.tags.iter());
            texts.any(|text| text.to_lowercase().contains(&term))
        });
        if let Some(guild_id) = channel.and_then(|channel| channel.guild_id) {
            stickers.sort_by_key(|sticker| sticker.guild_id != guild_id);
        }
        let rank = |sticker: &Rc<GuildSticker>| sticker_picker().get_usage_rank_for_sticker(sticker);
        let mut ranked: Vec<_> = stickers.into_iter().map(|sticker| (rank(&sticker), sticker)).collect();
        ranked.sort_by(|(rank_a, a), (rank_b, b)| {
            rank_b.total_cmp(rank_a).then_with(|| base::time::compare(&a.name, &b.name, "", "{}"))
        });
        ranked.into_iter().map(|(_, sticker)| sticker).collect()
    }

    pub fn handle_gateway_ready(&self, guilds: &[wire::GuildReady]) {
        let is_stale = rx::untracked(|| initialization().is_stale());
        let changed = rx::batch(|| {
            let present: HashSet<Id> = guilds.iter().map(|guild| guild.id).filter(|_| is_stale).collect();
            let known = self.guild_stickers.with(|guilds| guilds.len());
            if known > 0 {
                self.guild_stickers.update(|guilds| guilds.retain(|id, _| present.contains(id)));
            }
            let mut changed = !is_stale || self.guild_stickers.with(|guilds| guilds.len()) != known;
            for guild in guilds {
                let stickers = guild.stickers.value().map(|all| &all[..]).unwrap_or_default();
                changed |= self.set_guild_stickers(guild.id, stickers);
            }
            changed
        });
        if changed {
            STICKER_PICKER_RERENDER.dispatch(());
        }
    }

    /// Without a list, or with an empty one, nothing is said about the stickers.
    pub fn handle_guild_update(&self, guild_id: Id, stickers: Option<&[wire::Sticker]>) {
        if let Some(stickers) = stickers.filter(|stickers| !stickers.is_empty()) {
            self.set_guild_stickers(guild_id, stickers);
            STICKER_PICKER_RERENDER.dispatch(());
        }
    }

    pub fn handle_guild_stickers_update(&self, guild_id: Id, stickers: &[wire::Sticker]) {
        self.set_guild_stickers(guild_id, stickers);
        STICKER_PICKER_RERENDER.dispatch(());
        patch_guild_sticker_cache_from_gateway(guild_id, stickers);
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.set_guild_stickers(guild_id, &[]);
        STICKER_PICKER_RERENDER.dispatch(());
    }

    /// Whether something is new.
    fn set_guild_stickers(&self, guild_id: Id, stickers: &[wire::Sticker]) -> bool {
        let mut records: Vec<_> =
            stickers.iter().map(|sticker| Rc::new(GuildSticker::new(guild_id, sticker))).collect();
        records.sort_by_key(|sticker| std::cmp::Reverse(sticker.id));
        let known = rx::untracked(|| self.get_guild_stickers(guild_id));
        if *known == *records {
            return false;
        }
        self.guild_stickers.update(|guilds| {
            if records.is_empty() {
                guilds.shift_remove(&guild_id);
            } else {
                guilds.insert(guild_id, records.into());
            }
        });
        true
    }
}
