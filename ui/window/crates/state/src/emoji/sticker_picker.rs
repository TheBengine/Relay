// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/StickerPicker.ts

use crate::component_bus::STICKER_PICKER_RERENDER;
use crate::emoji::usage_frecency::*;
use crate::emoji::usage_sync::*;
use crate::expressions::guild_sticker::GuildSticker;
use base::{Id, Str};
use host::log::Logger;
use host::storage::persist;
use host::synced::preferences::StickerPickerState;
use host::synced::{field, synced_field};
use rx::Obs;
use std::collections::HashMap;
use std::rc::Rc;

const MAX_FRECENT_STICKERS: usize = 21;
const MAX_FAVORITE_STICKERS: usize = 500;
const MAX_COLLAPSED_STICKER_CATEGORIES: usize = 200;
const USAGE_SYNC_DEBOUNCE_MS: i32 = 1_500;
const LOGGER: Logger = Logger::new("StickerPicker");

/// Of `community:sticker` only the sticker counts.
fn normalize_sticker_usage_key(key: &str) -> Option<NormalizedKey> {
    if !is_valid_usage_key(key) {
        return None;
    }
    let sticker_id = key.rsplit(':').next().filter(|id| !id.is_empty())?;
    Some(NormalizedKey { key: key.to_string().into(), identity: sticker_id.to_string().into() })
}

fn get_sticker_key(sticker: &GuildSticker) -> Str {
    format!("{}:{}", sticker.guild_id, sticker.id).into()
}

/// Which stickers were used how often, which are favorites and which groups are folded.
pub struct StickerPickerStore {
    sticker_usage: Obs<Rc<UsageMap>>,
    pending_sticker_uses: Obs<PendingUses>,
    favorite_stickers: Obs<Vec<Str>>,
    collapsed_categories: Obs<Vec<Str>>,
    ranking: UsageRankingCache,
}

impl Default for StickerPickerStore {
    fn default() -> Self {
        Self {
            sticker_usage: Obs::default(),
            pending_sticker_uses: Obs::default(),
            favorite_stickers: Obs::default(),
            collapsed_categories: Obs::default(),
            ranking: UsageRankingCache::new(UsageRankFormula::General, normalize_sticker_usage_key),
        }
    }
}

rx::store!(pub fn sticker_picker() -> StickerPickerStore = StickerPickerStore::default(););

fn toggle(list: &Obs<Vec<Str>>, value: &str) {
    list.update(|list| match list.iter().position(|known| known == value) {
        Some(index) => {
            list.remove(index);
        }
        None => list.push(value.to_string().into()),
    });
    STICKER_PICKER_RERENDER.dispatch(());
}

impl StickerPickerStore {
    fn get_ranking(&self) -> Rc<UsageRanking> {
        self.ranking.get(&self.sticker_usage.get())
    }

    pub fn record_sticker_use(&self, sticker: &GuildSticker) {
        let (usage, pending) = (self.sticker_usage.get_untracked(), self.pending_sticker_uses.get_untracked());
        let recorded = record_uses(&usage, &pending, &[get_sticker_key(sticker)], now(), normalize_sticker_usage_key);
        rx::batch(|| {
            self.sticker_usage.set_always(Rc::new(recorded.usage));
            self.pending_sticker_uses.set(recorded.pending);
        });
    }

    pub fn toggle_favorite(&self, sticker: &GuildSticker) {
        let sticker_key = get_sticker_key(sticker);
        toggle(&self.favorite_stickers, &sticker_key);
        LOGGER.debug(format!("Toggled favorite sticker: {sticker_key}"));
    }

    pub fn toggle_category(&self, category: &str) {
        toggle(&self.collapsed_categories, category);
        LOGGER.debug(format!("Toggled category: {category}"));
    }

    pub fn is_favorite(&self, sticker: &GuildSticker) -> bool {
        self.favorite_stickers.with(|favorites| favorites.contains(&get_sticker_key(sticker)))
    }

    pub fn is_category_collapsed(&self, category_id: &str) -> bool {
        self.collapsed_categories.with(|collapsed| collapsed.iter().any(|known| known == category_id))
    }

    /// `limit`: 21 if nothing is said.
    pub fn get_frecent_stickers(
        &self,
        all_stickers: &[Rc<GuildSticker>],
        limit: Option<usize>,
    ) -> Vec<Rc<GuildSticker>> {
        let mut by_id: HashMap<Id, &Rc<GuildSticker>> =
            all_stickers.iter().map(|sticker| (sticker.id, sticker)).collect();
        let ranking = self.get_ranking();
        let found = ranking.ranked_keys.iter().filter_map(|key| {
            let identity = normalize_sticker_usage_key(key)?.identity;
            by_id.remove(&Id::parse(&identity)?).cloned()
        });
        found.take(limit.unwrap_or(MAX_FRECENT_STICKERS)).collect()
    }

    pub fn get_favorite_stickers(&self, all_stickers: &[Rc<GuildSticker>]) -> Vec<Rc<GuildSticker>> {
        all_stickers.iter().filter(|sticker| self.is_favorite(sticker)).cloned().collect()
    }

    pub fn get_usage_rank_for_sticker(&self, sticker: &GuildSticker) -> f64 {
        self.get_ranking().rank_by_identity.get(sticker.id.to_string().as_str()).copied().unwrap_or(0.0)
    }

    fn to_message(&self) -> StickerPickerState {
        StickerPickerState {
            usage: self.sticker_usage.with(|usage| write_usage_map(usage)),
            favorite_sticker_ids: self.favorite_stickers.get(),
            collapsed_category_ids: self.collapsed_categories.get(),
            ..Default::default()
        }
    }

    fn apply_message(&self, message: &StickerPickerState) {
        self.sticker_usage.set(Rc::new(read_usage_map(&message.usage, now(), normalize_sticker_usage_key)));
        self.favorite_stickers.set(dedupe_bounded_ids(&message.favorite_sticker_ids, MAX_FAVORITE_STICKERS));
        self.collapsed_categories
            .set(dedupe_bounded_ids(&message.collapsed_category_ids, MAX_COLLAPSED_STICKER_CATEGORIES));
    }
}

static SYNC_SOURCES: [UsageSyncSource<StickerPickerStore, StickerPickerState>; 1] = [UsageSyncSource {
    read: |message| &message.usage,
    write: |message, usage| message.usage = usage,
    pending: |store| &store.pending_sticker_uses,
    normalize: normalize_sticker_usage_key,
}];

fn copy_lists(from: &StickerPickerState, to: &mut StickerPickerState) {
    to.favorite_sticker_ids = from.favorite_sticker_ids.clone();
    to.collapsed_category_ids = from.collapsed_category_ids.clone();
}

pub fn start() {
    let store = sticker_picker();
    persist("StickerPickerPendingUses").field("pendingStickerUses", &store.pending_sticker_uses).start();
    let (to_message, apply_message) = (StickerPickerStore::to_message, StickerPickerStore::apply_message);
    let field =
        synced_field(field::STICKER_PICKER, store, to_message, apply_message).debounce_ms(USAGE_SYNC_DEBOUNCE_MS);
    UsageSyncHooks { store, sources: &SYNC_SOURCES, lists: copy_lists }.follow(field).start();
}
