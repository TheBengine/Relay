// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/MemesPicker.ts

use crate::emoji::usage_frecency::*;
use crate::emoji::usage_sync::*;
use crate::expressions::favorite_meme::FavoriteMeme;
use base::{Id, Str};
use host::storage::persist;
use host::synced::preferences::MemesPickerState;
use host::synced::{field, synced_field};
use rx::Obs;
use std::collections::HashMap;
use std::rc::Rc;

const MAX_FRECENT_MEMES: usize = 21;
const MAX_FAVORITE_MEMES: usize = 500;
const MAX_COLLAPSED_MEME_CATEGORIES: usize = 200;
const USAGE_SYNC_DEBOUNCE_MS: i32 = 1_500;

/// Which saved media were used how often.
pub struct MemesPickerStore {
    meme_usage: Obs<Rc<UsageMap>>,
    pending_meme_uses: Obs<PendingUses>,
    favorite_memes: Obs<Vec<Str>>,
    collapsed_categories: Obs<Vec<Str>>,
    ranking: UsageRankingCache,
}

impl Default for MemesPickerStore {
    fn default() -> Self {
        Self {
            meme_usage: Obs::default(),
            pending_meme_uses: Obs::default(),
            favorite_memes: Obs::default(),
            collapsed_categories: Obs::default(),
            ranking: UsageRankingCache::new(UsageRankFormula::General, normalize_plain_usage_key),
        }
    }
}

rx::store!(pub fn memes_picker() -> MemesPickerStore = MemesPickerStore::default(););

impl MemesPickerStore {
    fn get_ranking(&self) -> Rc<UsageRanking> {
        self.ranking.get(&self.meme_usage.get())
    }

    pub fn record_meme_use(&self, meme_id: Id) {
        let (usage, pending) = (self.meme_usage.get_untracked(), self.pending_meme_uses.get_untracked());
        let key = Str::from(meme_id.to_string());
        let recorded = record_uses(&usage, &pending, &[key], now(), normalize_plain_usage_key);
        rx::batch(|| {
            self.meme_usage.set_always(Rc::new(recorded.usage));
            self.pending_meme_uses.set(recorded.pending);
        });
    }

    /// `limit`: 21 if nothing is said.
    pub fn get_frecent_memes(&self, all_memes: &[Rc<FavoriteMeme>], limit: Option<usize>) -> Vec<Rc<FavoriteMeme>> {
        let mut by_id: HashMap<Id, &Rc<FavoriteMeme>> = all_memes.iter().map(|meme| (meme.id, meme)).collect();
        let ranking = self.get_ranking();
        let found = ranking.ranked_keys.iter().filter_map(|key| by_id.remove(&Id::parse(key)?).cloned());
        found.take(limit.unwrap_or(MAX_FRECENT_MEMES)).collect()
    }

    pub fn get_usage_rank_for_meme(&self, meme: &FavoriteMeme) -> f64 {
        self.get_ranking().rank_by_identity.get(meme.id.to_string().as_str()).copied().unwrap_or(0.0)
    }

    fn to_message(&self) -> MemesPickerState {
        MemesPickerState {
            usage: self.meme_usage.with(|usage| write_usage_map(usage)),
            favorite_meme_ids: self.favorite_memes.get(),
            collapsed_category_ids: self.collapsed_categories.get(),
            ..Default::default()
        }
    }

    fn apply_message(&self, message: &MemesPickerState) {
        self.meme_usage.set(Rc::new(read_usage_map(&message.usage, now(), normalize_plain_usage_key)));
        self.favorite_memes.set(dedupe_bounded_ids(&message.favorite_meme_ids, MAX_FAVORITE_MEMES));
        self.collapsed_categories
            .set(dedupe_bounded_ids(&message.collapsed_category_ids, MAX_COLLAPSED_MEME_CATEGORIES));
    }
}

static SYNC_SOURCES: [UsageSyncSource<MemesPickerStore, MemesPickerState>; 1] = [UsageSyncSource {
    read: |message| &message.usage,
    write: |message, usage| message.usage = usage,
    pending: |store| &store.pending_meme_uses,
    normalize: normalize_plain_usage_key,
}];

fn copy_lists(from: &MemesPickerState, to: &mut MemesPickerState) {
    to.favorite_meme_ids = from.favorite_meme_ids.clone();
    to.collapsed_category_ids = from.collapsed_category_ids.clone();
}

pub fn start() {
    let store = memes_picker();
    persist("MemesPickerPendingUses").field("pendingMemeUses", &store.pending_meme_uses).start();
    let field = synced_field(field::MEMES_PICKER, store, MemesPickerStore::to_message, MemesPickerStore::apply_message)
        .debounce_ms(USAGE_SYNC_DEBOUNCE_MS);
    UsageSyncHooks { store, sources: &SYNC_SOURCES, lists: copy_lists }.follow(field).start();
}
