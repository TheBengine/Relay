// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/emoji/state/UsageFrecency.ts
// Reading, writing and merging what the server keeps: usage_sync.rs.

use base::time;
use base::Str;
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The newest uses last, never more than ten.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageEntry {
    pub count: u32,
    pub recent_uses: Vec<i64>,
}
pub type UsageMap = IndexMap<Str, UsageEntry>;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PendingUse {
    pub key: Str,
    pub at: i64,
}

/// Uses that the server does not have yet, the newest last.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PendingUses(pub Rc<Vec<PendingUse>>);

/// Both are the same for something that has several keys, such as an emoji of a community that was left.
#[derive(Clone, Debug, PartialEq)]
pub struct NormalizedKey {
    pub key: Str,
    pub identity: Str,
}
pub type UsageKeyNormalizer = fn(&str) -> Option<NormalizedKey>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageRankFormula {
    General,
    Reaction,
}

#[derive(Debug, Default)]
pub struct UsageRanking {
    pub version: u32,
    pub ranked_keys: Vec<Str>,
    pub score_by_identity: HashMap<Str, f64>,
    pub rank_by_identity: HashMap<Str, f64>,
}

const MAX_RECENT_USES: usize = 10;
pub(super) const MAX_SAVED_USAGE_KEYS: usize = 100;
pub(super) const MAX_USAGE_COUNT: u32 = 100_000;
const MAX_USAGE_KEY_LENGTH: usize = 256;
const MAX_PENDING_USES: usize = 1_000;
const USE_WEIGHT_BY_MAX_AGE_DAYS: [(f64, f64); 5] =
    [(3.0, 100.0), (15.0, 70.0), (30.0, 50.0), (45.0, 30.0), (80.0, 10.0)];
const OLDEST_USE_WEIGHT: f64 = 1.0;
const MS_PER_DAY: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
const RANKING_REFRESH_MS: f64 = 60.0 * 60.0 * 1000.0;

pub fn now() -> i64 {
    time::now() as i64
}

pub fn is_valid_usage_key(key: &str) -> bool {
    !key.is_empty() && base::text::utf16_len(key) <= MAX_USAGE_KEY_LENGTH
}

pub fn normalize_plain_usage_key(key: &str) -> Option<NormalizedKey> {
    let key = Str::from(key.to_string());
    is_valid_usage_key(&key).then(|| NormalizedKey { key: key.clone(), identity: key })
}

fn use_weight(used_at: i64, now: i64) -> f64 {
    let age_days = ((now - used_at).max(0) as f64 / MS_PER_DAY).floor();
    let weight = USE_WEIGHT_BY_MAX_AGE_DAYS.iter().find(|(max_age_days, _)| age_days <= *max_age_days);
    weight.map_or(OLDEST_USE_WEIGHT, |(_, weight)| *weight)
}

pub fn usage_score(entry: &UsageEntry, now: i64) -> f64 {
    entry.recent_uses.iter().map(|used_at| use_weight(*used_at, now)).sum()
}

fn general_rank(entry: &UsageEntry, score: f64) -> f64 {
    ((f64::from(entry.count) * score) / entry.recent_uses.len() as f64).ceil()
}

fn reaction_rank(entry: &UsageEntry, score: f64, max_count: u32) -> f64 {
    (1000.0 * (0.2 * (f64::from(entry.count) / f64::from(max_count)) + 0.8 * (score / 1000.0))).trunc()
}

pub(super) fn newest_uses(mut uses: Vec<i64>) -> Vec<i64> {
    uses.sort();
    uses.split_off(uses.len().saturating_sub(MAX_RECENT_USES))
}

pub(super) fn record_use(existing: Option<&UsageEntry>, used_at: i64) -> UsageEntry {
    let existing = existing.cloned().unwrap_or_default();
    let mut uses = existing.recent_uses;
    uses.push(used_at);
    UsageEntry { count: (existing.count + 1).min(MAX_USAGE_COUNT), recent_uses: newest_uses(uses) }
}

pub(super) fn last_use(entry: &UsageEntry) -> i64 {
    entry.recent_uses.last().copied().unwrap_or(0)
}

/// Under which key something is counted already.
pub(super) struct UsageIdentityIndex {
    key_by_identity: HashMap<Str, Str>,
    normalize: UsageKeyNormalizer,
}
impl UsageIdentityIndex {
    pub fn new(usage: &UsageMap, normalize: UsageKeyNormalizer) -> Self {
        let known = |key: &Str| Some((normalize(key)?.identity, key.clone()));
        Self { key_by_identity: usage.keys().filter_map(known).collect(), normalize }
    }
    pub fn resolve(&mut self, key: &str) -> Option<Str> {
        let normalized = (self.normalize)(key)?;
        Some(self.key_by_identity.entry(normalized.identity).or_insert(normalized.key).clone())
    }
}

pub struct RecordedUses {
    pub usage: UsageMap,
    pub pending: PendingUses,
    pub invalid_keys: Vec<Str>,
}

pub fn record_uses(
    usage: &UsageMap,
    pending: &PendingUses,
    keys: &[Str],
    used_at: i64,
    normalize: UsageKeyNormalizer,
) -> RecordedUses {
    let mut index = UsageIdentityIndex::new(usage, normalize);
    let (mut usage, mut pending, mut invalid_keys) = (usage.clone(), (*pending.0).clone(), Vec::new());
    for raw_key in keys {
        let Some(key) = index.resolve(raw_key) else {
            invalid_keys.push(raw_key.clone());
            continue;
        };
        let entry = record_use(usage.get(&key), used_at);
        usage.insert(key.clone(), entry);
        pending.push(PendingUse { key, at: used_at });
    }
    RecordedUses { usage, pending: newest_pending(pending), invalid_keys }
}

fn newest_pending(mut pending: Vec<PendingUse>) -> PendingUses {
    pending.drain(..pending.len().saturating_sub(MAX_PENDING_USES));
    PendingUses(Rc::new(pending))
}

/// `sanitizePendingUses`: what is not a use is left out.
impl<'de> Deserialize<'de> for PendingUses {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let stored = serde_json::Value::deserialize(from)?;
        let pending = stored.as_array().into_iter().flatten().filter_map(|item| {
            let key = item.get("key")?.as_str().filter(|key| is_valid_usage_key(key))?;
            let at = item.get("at")?.as_f64().filter(|at| at.is_finite() && *at > 0.0)?;
            Some(PendingUse { key: key.to_string().into(), at: at as i64 })
        });
        Ok(newest_pending(pending.collect()))
    }
}

/// Counts again only when something was used, or an hour began.
pub struct UsageRankingCache {
    cached: RefCell<Option<(Rc<UsageMap>, f64, Rc<UsageRanking>)>>,
    version: Cell<u32>,
    formula: UsageRankFormula,
    normalize: UsageKeyNormalizer,
}
impl UsageRankingCache {
    pub fn new(formula: UsageRankFormula, normalize: UsageKeyNormalizer) -> Self {
        Self { cached: RefCell::default(), version: Cell::new(0), formula, normalize }
    }
    pub fn get(&self, usage: &Rc<UsageMap>) -> Rc<UsageRanking> {
        let now = time::now();
        let period = (now / RANKING_REFRESH_MS).floor();
        if let Some((of, at, ranking)) = &*self.cached.borrow() {
            if Rc::ptr_eq(of, usage) && *at == period {
                return ranking.clone();
            }
        }
        self.version.set(self.version.get() + 1);
        let ranking = Rc::new(rank_usage_map(usage, now as i64, self.version.get(), self.formula, self.normalize));
        *self.cached.borrow_mut() = Some((usage.clone(), period, ranking.clone()));
        ranking
    }
}

pub fn rank_usage_map(
    usage: &UsageMap,
    now: i64,
    version: u32,
    formula: UsageRankFormula,
    normalize: UsageKeyNormalizer,
) -> UsageRanking {
    let used = usage.values().filter(|entry| !entry.recent_uses.is_empty());
    let max_count = used.map(|entry| entry.count).max().unwrap_or(0);
    let mut ranking = UsageRanking { version, ..Default::default() };
    let mut ranked = Vec::new();
    for (key, entry) in usage {
        let score = usage_score(entry, now);
        if score <= 0.0 {
            continue;
        }
        let Some(NormalizedKey { identity, .. }) = normalize(key) else { continue };
        let rank = match formula {
            UsageRankFormula::General => general_rank(entry, score),
            UsageRankFormula::Reaction => reaction_rank(entry, score, max_count),
        };
        ranking.score_by_identity.insert(identity.clone(), score);
        ranking.rank_by_identity.insert(identity, rank);
        ranked.push((key.clone(), rank));
    }
    ranked.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    ranking.ranked_keys = ranked.into_iter().map(|(key, _)| key).collect();
    ranking
}

pub fn dedupe_bounded_ids(ids: &[Str], max_ids: usize) -> Vec<Str> {
    let mut seen = HashSet::new();
    let valid = ids.iter().filter(|id| is_valid_usage_key(id));
    valid.filter(|id| seen.insert((*id).clone())).take(max_ids).cloned().collect()
}
