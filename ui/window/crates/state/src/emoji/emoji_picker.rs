// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/EmojiPicker.ts

use crate::component_bus::EMOJI_PICKER_RERENDER;
use crate::emoji::emoji_types::FlatEmoji;
use crate::emoji::usage_frecency::*;
use crate::emoji::usage_sync::*;
use base::unicode_emojis::unicode_emojis;
use base::{Id, Str};
use host::log::Logger;
use host::storage::persist;
use host::synced::preferences::EmojiPickerState;
use host::synced::{field, synced_field};
use indexmap::IndexSet;
use rx::Obs;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("EmojiPicker");

pub const UNICODE_EMOJI_USAGE_KEY_PREFIX: &str = "unicode:";
pub const CUSTOM_EMOJI_USAGE_KEY_PREFIX: &str = "custom:";

const MAX_FRECENT_EMOJIS: usize = 42;
const MAX_FAVORITE_EMOJIS: usize = 500;
const MAX_COLLAPSED_CATEGORIES: usize = 200;
const USAGE_SYNC_DEBOUNCE_MS: i32 = 1_500;
const DEFAULT_EMOJI_KEYS: [Str; 4] = [
    Str::Static("unicode:thumbsup"),
    Str::Static("unicode:ok_hand"),
    Str::Static("unicode:tada"),
    Str::Static("unicode:heart"),
];

pub fn get_emoji_usage_key(emoji: &FlatEmoji) -> Str {
    let key = match emoji.id {
        Some(id) => {
            let guild_id = emoji.guild_id.map(|id| id.to_string()).unwrap_or_default();
            format!("{CUSTOM_EMOJI_USAGE_KEY_PREFIX}{guild_id}:{id}")
        }
        None => format!("{UNICODE_EMOJI_USAGE_KEY_PREFIX}{}", emoji.unique_name),
    };
    key.into()
}

pub fn get_custom_emoji_id_from_usage_key(key: &str) -> Option<Id> {
    let (_, emoji_id) = key.strip_prefix(CUSTOM_EMOJI_USAGE_KEY_PREFIX)?.rsplit_once(':')?;
    Id::parse(emoji_id).filter(|id| id.is_snowflake())
}

fn normalize_emoji_usage_key(key: &str) -> Option<NormalizedKey> {
    if !is_valid_usage_key(key) {
        return None;
    }
    if let Some(name) = key.strip_prefix(UNICODE_EMOJI_USAGE_KEY_PREFIX) {
        let emoji = unicode_emojis().find_by_shortcode_name(name);
        let name = emoji.map_or(name, |emoji| emoji.unique_name);
        let key = Str::from(format!("{UNICODE_EMOJI_USAGE_KEY_PREFIX}{name}"));
        return Some(NormalizedKey { key: key.clone(), identity: key });
    }
    let emoji_id = get_custom_emoji_id_from_usage_key(key)?;
    let identity = format!("{CUSTOM_EMOJI_USAGE_KEY_PREFIX}{emoji_id}").into();
    Some(NormalizedKey { key: key.to_string().into(), identity })
}

fn get_emoji_usage_identity(emoji: &FlatEmoji) -> Option<Str> {
    normalize_emoji_usage_key(&get_emoji_usage_key(emoji)).map(|normalized| normalized.identity)
}

/// Which emojis were used how often, which are favorites and which groups are folded.
pub struct EmojiPickerStore {
    emoji_usage: Obs<Rc<UsageMap>>,
    reaction_usage: Obs<Rc<UsageMap>>,
    pub(super) pending_emoji_uses: Obs<PendingUses>,
    pub(super) pending_reaction_uses: Obs<PendingUses>,
    favorite_emojis: Obs<Rc<IndexSet<Str>>>,
    collapsed_categories: Obs<Rc<IndexSet<Str>>>,
    general_ranking: UsageRankingCache,
    reaction_ranking: UsageRankingCache,
}

impl Default for EmojiPickerStore {
    fn default() -> Self {
        Self {
            emoji_usage: Obs::default(),
            reaction_usage: Obs::default(),
            pending_emoji_uses: Obs::default(),
            pending_reaction_uses: Obs::default(),
            favorite_emojis: Obs::default(),
            collapsed_categories: Obs::default(),
            general_ranking: UsageRankingCache::new(UsageRankFormula::General, normalize_emoji_usage_key),
            reaction_ranking: UsageRankingCache::new(UsageRankFormula::Reaction, normalize_emoji_usage_key),
        }
    }
}

rx::store!(pub fn emoji_picker() -> EmojiPickerStore = EmojiPickerStore::default(););

impl EmojiPickerStore {
    pub fn get_ranking(&self) -> Rc<UsageRanking> {
        self.general_ranking.get(&self.emoji_usage.get())
    }
    pub fn get_reaction_ranking(&self) -> Rc<UsageRanking> {
        self.reaction_ranking.get(&self.reaction_usage.get())
    }

    fn record_uses(&self, usage: &Obs<Rc<UsageMap>>, pending: &Obs<PendingUses>, emoji_keys: &[Str], used_at: i64) {
        let recorded = record_uses(
            &usage.get_untracked(),
            &pending.get_untracked(),
            emoji_keys,
            used_at,
            normalize_emoji_usage_key,
        );
        for key in &recorded.invalid_keys {
            LOGGER.warn(format!("Ignored usage tracking for invalid emoji key: {key}"));
        }
        usage.set_always(Rc::new(recorded.usage));
        pending.set(recorded.pending);
    }

    pub fn record_message_emoji_uses(&self, emoji_keys: &[Str]) {
        if !emoji_keys.is_empty() {
            rx::batch(|| self.record_uses(&self.emoji_usage, &self.pending_emoji_uses, emoji_keys, now()));
        }
    }

    pub fn record_reaction_emoji_use(&self, emoji_key: Str) {
        let (keys, used_at) = ([emoji_key], now());
        rx::batch(|| {
            self.record_uses(&self.emoji_usage, &self.pending_emoji_uses, &keys, used_at);
            self.record_uses(&self.reaction_usage, &self.pending_reaction_uses, &keys, used_at);
        });
    }

    pub fn favorite_emojis(&self) -> Rc<IndexSet<Str>> {
        self.favorite_emojis.get()
    }

    pub fn toggle_favorite(&self, emoji_key: &str) {
        let mut favorites = (*self.favorite_emojis.get_untracked()).clone();
        if !favorites.shift_remove(emoji_key) {
            if favorites.len() >= MAX_FAVORITE_EMOJIS {
                LOGGER.warn(format!("Favorite emoji limit of {MAX_FAVORITE_EMOJIS} reached; ignoring {emoji_key}"));
                return;
            }
            favorites.insert(emoji_key.to_string().into());
        }
        self.favorite_emojis.set(Rc::new(favorites));
        EMOJI_PICKER_RERENDER.dispatch(());
    }

    pub fn toggle_category(&self, category: &str) {
        let mut collapsed = (*self.collapsed_categories.get_untracked()).clone();
        if !collapsed.shift_remove(category) {
            if collapsed.len() >= MAX_COLLAPSED_CATEGORIES {
                return;
            }
            collapsed.insert(category.to_string().into());
        }
        self.collapsed_categories.set(Rc::new(collapsed));
        EMOJI_PICKER_RERENDER.dispatch(());
    }

    pub fn is_favorite(&self, emoji: &FlatEmoji) -> bool {
        self.favorite_emojis.with(|favorites| !favorites.is_empty() && favorites.contains(&get_emoji_usage_key(emoji)))
    }

    pub fn is_category_collapsed(&self, category_id: &str) -> bool {
        self.collapsed_categories.with(|collapsed| collapsed.contains(category_id))
    }

    pub fn get_default_emoji_keys(&self) -> &'static [Str] {
        &DEFAULT_EMOJI_KEYS
    }

    pub fn get_frecent_emoji_keys<'a>(&self, ranking: &'a UsageRanking) -> &'a [Str] {
        if ranking.ranked_keys.is_empty() {
            &DEFAULT_EMOJI_KEYS
        } else {
            &ranking.ranked_keys
        }
    }

    /// `limit`: 42 if nothing is said, 0 is all. `ranking`: that of [`Self::get_ranking`] if nothing is said.
    pub fn get_frecent_emojis(
        &self,
        all_emojis: &[Rc<FlatEmoji>],
        limit: Option<usize>,
        ranking: Option<&UsageRanking>,
    ) -> Vec<Rc<FlatEmoji>> {
        let own = ranking.is_none().then(|| self.get_ranking());
        let Some(ranking) = ranking.or(own.as_deref()) else { return Vec::new() };
        let mut by_identity: HashMap<Str, &Rc<FlatEmoji>> = HashMap::new();
        for emoji in all_emojis {
            if let Some(identity) = get_emoji_usage_identity(emoji) {
                by_identity.entry(identity).or_insert(emoji);
            }
        }
        let mut seen = HashSet::new();
        let found = self.get_frecent_emoji_keys(ranking).iter().filter_map(|key| {
            let identity = normalize_emoji_usage_key(key)?.identity;
            let emoji = by_identity.get(&identity)?;
            seen.insert(identity).then(|| (*emoji).clone())
        });
        match limit.unwrap_or(MAX_FRECENT_EMOJIS) {
            0 => found.collect(),
            limit => found.take(limit).collect(),
        }
    }

    pub fn get_favorite_emojis(&self, all_emojis: &[Rc<FlatEmoji>]) -> Vec<Rc<FlatEmoji>> {
        all_emojis.iter().filter(|emoji| self.is_favorite(emoji)).cloned().collect()
    }

    pub fn get_usage_score(&self, emoji: &FlatEmoji, ranking: &UsageRanking) -> f64 {
        let identity = get_emoji_usage_identity(emoji);
        identity.and_then(|identity| ranking.score_by_identity.get(&identity).copied()).unwrap_or(0.0)
    }

    /// Who never used an emoji begins with four of them.
    fn seed_default_usage(&self) {
        let has_none = |usage: &Obs<Rc<UsageMap>>, pending: &Obs<PendingUses>| {
            usage.get_untracked().is_empty() && pending.get_untracked().0.is_empty()
        };
        if has_none(&self.emoji_usage, &self.pending_emoji_uses) {
            let nothing = PendingUses::default();
            let seeded = record_uses(&UsageMap::new(), &nothing, &DEFAULT_EMOJI_KEYS, now(), normalize_emoji_usage_key);
            self.emoji_usage.set(Rc::new(seeded.usage));
        }
        if has_none(&self.reaction_usage, &self.pending_reaction_uses) {
            self.reaction_usage.set(self.emoji_usage.get_untracked());
        }
    }

    pub(super) fn to_message(&self) -> EmojiPickerState {
        EmojiPickerState {
            usage: self.emoji_usage.with(|usage| write_usage_map(usage)),
            reaction_usage: self.reaction_usage.with(|usage| write_usage_map(usage)),
            favorite_emoji_ids: self.favorite_emojis.with(|ids| ids.iter().cloned().collect()),
            collapsed_category_ids: self.collapsed_categories.with(|ids| ids.iter().cloned().collect()),
            ..Default::default()
        }
    }

    pub(super) fn apply_message(&self, message: &EmojiPickerState) {
        let now = now();
        let usage = |of: &WireUsage| Rc::new(read_usage_map(of, now, normalize_emoji_usage_key));
        let ids = |ids: &[Str], most: usize| Rc::new(dedupe_bounded_ids(ids, most).into_iter().collect());
        self.emoji_usage.set(usage(&message.usage));
        self.reaction_usage.set(usage(&message.reaction_usage));
        self.favorite_emojis.set(ids(&message.favorite_emoji_ids, MAX_FAVORITE_EMOJIS));
        self.collapsed_categories.set(ids(&message.collapsed_category_ids, MAX_COLLAPSED_CATEGORIES));
    }
}

pub(super) static SYNC_SOURCES: [UsageSyncSource<EmojiPickerStore, EmojiPickerState>; 2] = [
    UsageSyncSource {
        read: |message| &message.usage,
        write: |message, usage| message.usage = usage,
        pending: |store| &store.pending_emoji_uses,
        normalize: normalize_emoji_usage_key,
    },
    UsageSyncSource {
        read: |message| if message.reaction_usage.is_empty() { &message.usage } else { &message.reaction_usage },
        write: |message, usage| message.reaction_usage = usage,
        pending: |store| &store.pending_reaction_uses,
        normalize: normalize_emoji_usage_key,
    },
];

pub(super) fn copy_lists(from: &EmojiPickerState, to: &mut EmojiPickerState) {
    to.favorite_emoji_ids = from.favorite_emoji_ids.clone();
    to.collapsed_category_ids = from.collapsed_category_ids.clone();
}

pub fn start() {
    let store = emoji_picker();
    persist("EmojiPickerPendingUses")
        .field("pendingEmojiUses", &store.pending_emoji_uses)
        .field("pendingReactionUses", &store.pending_reaction_uses)
        .start();
    let field = synced_field(field::EMOJI_PICKER, store, EmojiPickerStore::to_message, EmojiPickerStore::apply_message)
        .debounce_ms(USAGE_SYNC_DEBOUNCE_MS)
        .on_server_loaded(EmojiPickerStore::seed_default_usage);
    UsageSyncHooks { store, sources: &SYNC_SOURCES, lists: copy_lists }.follow(field).start();
}
