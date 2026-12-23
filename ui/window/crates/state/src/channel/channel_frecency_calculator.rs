// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/utils/ChannelFrecencyCalculator.ts

use base::Id;
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelFrecencyEntry {
    pub hit_count: f64,
    pub recent_hits: Vec<f64>,
    #[serde(default = "uncomputed")]
    pub heat: f64,
    #[serde(default)]
    pub score: f64,
}

pub type ChannelFrecencyHistory = IndexMap<Id, ChannelFrecencyEntry>;

/// An entry as the synced preferences carry it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChannelFrecencyWireEntry {
    pub total_uses: f64,
    pub recent_uses_ms: Vec<i64>,
}

pub type ChannelFrecencyWireUsage = IndexMap<Id, ChannelFrecencyWireEntry>;

const CHANNEL_FRECENCY_MAX_ITEMS: usize = 100;
const CHANNEL_FRECENCY_MAX_SAMPLES: usize = 10;
const CHANNEL_FRECENCY_UNCOMPUTED: f64 = -1.0;

const DAY_MS: f64 = 86_400_000.0;
const MINUTE_MS: f64 = 60_000.0;

fn uncomputed() -> f64 {
    CHANNEL_FRECENCY_UNCOMPUTED
}

fn utc_offset_minutes(_timestamp: f64) -> f64 {
    #[cfg(target_arch = "wasm32")]
    return -js_sys::Date::new(&_timestamp.into()).get_timezone_offset();
    #[cfg(not(target_arch = "wasm32"))]
    0.0
}

fn channel_frecency_day_diff(now: f64, then: f64) -> f64 {
    let zone_delta = (utc_offset_minutes(then) - utc_offset_minutes(now)) * MINUTE_MS;
    ((now - then - zone_delta) / DAY_MS).trunc()
}

fn channel_frecency_weight(days: f64) -> f64 {
    match days {
        d if d == 0.0 => 100.0,
        d if (1.0..2.0).contains(&d) => 70.0,
        d if (2.0..4.0).contains(&d) => 50.0,
        d if (4.0..7.0).contains(&d) => 30.0,
        d if d >= 7.0 => 10.0,
        _ => 1.0,
    }
}

fn score_recent_uses(recent_hits: &[f64], now: f64) -> f64 {
    let sampled = recent_hits.iter().take(CHANNEL_FRECENCY_MAX_SAMPLES);
    sampled.map(|hit| channel_frecency_weight(channel_frecency_day_diff(now, *hit))).sum()
}

/// The newest ten, which stand last.
fn keep_samples(hits: &mut Vec<f64>) {
    let over = hits.len().saturating_sub(CHANNEL_FRECENCY_MAX_SAMPLES);
    hits.drain(..over);
}

pub fn track_channel_use(history: &mut ChannelFrecencyHistory, key: Id, timestamp: Option<f64>) {
    let at = timestamp.unwrap_or_else(base::time::now);
    match history.get_mut(&key) {
        None => {
            let entry = ChannelFrecencyEntry { hit_count: 1.0, recent_hits: vec![at], heat: CHANNEL_FRECENCY_UNCOMPUTED, score: 0.0 };
            history.insert(key, entry);
        }
        Some(entry) => {
            entry.recent_hits.push(at);
            if timestamp.is_some() {
                entry.recent_hits.sort_by(f64::total_cmp);
            }
            keep_samples(&mut entry.recent_hits);
            entry.hit_count += 1.0;
            entry.heat = CHANNEL_FRECENCY_UNCOMPUTED;
        }
    }
}

pub fn compute_channel_frecency(history: &mut ChannelFrecencyHistory, now: f64) {
    history.retain(|_, entry| {
        if entry.heat != CHANNEL_FRECENCY_UNCOMPUTED {
            return true;
        }
        let score = score_recent_uses(&entry.recent_hits, now);
        if score > 0.0 {
            entry.heat = (entry.hit_count * (score / entry.recent_hits.len() as f64)).ceil();
            entry.score = score;
        }
        score > 0.0
    });
}

fn find_oldest_last_use_key(history: &ChannelFrecencyHistory) -> Option<Id> {
    let mut oldest = None;
    let mut oldest_use = f64::INFINITY;
    for (key, entry) in history {
        if let Some(last) = entry.recent_hits.last().filter(|last| **last < oldest_use) {
            oldest = Some(*key);
            oldest_use = *last;
        }
    }
    oldest
}

pub fn cap_channel_frecency_history(history: &mut ChannelFrecencyHistory) {
    while history.len() > CHANNEL_FRECENCY_MAX_ITEMS {
        let Some(oldest) = find_oldest_last_use_key(history) else { return };
        history.shift_remove(&oldest);
    }
}

pub fn rank_frequent_channel_ids(history: &ChannelFrecencyHistory, resolve_record_id: impl Fn(Id) -> Option<Id>) -> Vec<Id> {
    let mut ranked: Vec<(Id, f64)> =
        history.iter().filter_map(|(key, entry)| Some((resolve_record_id(*key)?, entry.heat))).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked.into_iter().take(CHANNEL_FRECENCY_MAX_ITEMS).map(|(id, _)| id).collect()
}

pub fn channel_frecency_history_to_wire(history: &ChannelFrecencyHistory) -> ChannelFrecencyWireUsage {
    let entry = |entry: &ChannelFrecencyEntry| ChannelFrecencyWireEntry {
        total_uses: entry.hit_count,
        recent_uses_ms: entry.recent_hits.iter().map(|hit| *hit as i64).collect(),
    };
    history.iter().map(|(key, value)| (*key, entry(value))).collect()
}

fn is_use_timestamp(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn read_wire_uses(entry: Option<&ChannelFrecencyWireEntry>) -> Vec<f64> {
    let uses = entry.map(|entry| entry.recent_uses_ms.as_slice()).unwrap_or_default();
    uses.iter().map(|at| *at as f64).filter(|at| is_use_timestamp(*at)).collect()
}

pub fn channel_frecency_history_from_wire(usage: &ChannelFrecencyWireUsage, now: f64) -> ChannelFrecencyHistory {
    let revived = usage.iter().map(|(key, entry)| {
        let recent_hits = read_wire_uses(Some(entry));
        (*key, ChannelFrecencyEntry { hit_count: entry.total_uses, recent_hits, heat: CHANNEL_FRECENCY_UNCOMPUTED, score: 0.0 })
    });
    restore_channel_frecency_history(revived, now)
}

pub fn merge_channel_frecency_wire_usage(
    local: &ChannelFrecencyWireUsage,
    incoming: &ChannelFrecencyWireUsage,
    now: f64,
) -> ChannelFrecencyWireUsage {
    let mut merged = ChannelFrecencyHistory::new();
    let keys: IndexSet<Id> = local.keys().chain(incoming.keys()).copied().collect();
    for key in keys {
        let (mine, theirs) = (local.get(&key), incoming.get(&key));
        let mut uses = read_wire_uses(mine);
        uses.extend(read_wire_uses(theirs));
        uses.sort_by(f64::total_cmp);
        uses.dedup();
        if uses.is_empty() {
            continue;
        }
        let total = f64::max(mine.map_or(0.0, |entry| entry.total_uses), theirs.map_or(0.0, |entry| entry.total_uses));
        if !total.is_finite() || total <= 0.0 {
            continue;
        }
        keep_samples(&mut uses);
        merged.insert(key, ChannelFrecencyEntry { hit_count: total, recent_hits: uses, heat: CHANNEL_FRECENCY_UNCOMPUTED, score: 0.0 });
    }
    compute_channel_frecency(&mut merged, now);
    cap_channel_frecency_history(&mut merged);
    channel_frecency_history_to_wire(&merged)
}

pub fn restore_channel_frecency_history(
    revived: impl IntoIterator<Item = (Id, ChannelFrecencyEntry)>,
    now: f64,
) -> ChannelFrecencyHistory {
    let mut history = ChannelFrecencyHistory::new();
    for (key, mut entry) in revived {
        if !entry.hit_count.is_finite() {
            continue;
        }
        entry.recent_hits.retain(|at| is_use_timestamp(*at));
        entry.heat = CHANNEL_FRECENCY_UNCOMPUTED;
        entry.score = 0.0;
        history.insert(key, entry);
    }
    compute_channel_frecency(&mut history, now);
    history
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: f64 = 1_790_000_000_000.0;

    #[test]
    fn counts_newer_uses_more() {
        let mut history = ChannelFrecencyHistory::new();
        track_channel_use(&mut history, Id(1), Some(NOW - 3.0 * DAY_MS));
        track_channel_use(&mut history, Id(1), Some(NOW - 10.0 * DAY_MS));
        track_channel_use(&mut history, Id(2), Some(NOW));
        compute_channel_frecency(&mut history, NOW);
        // Two uses, (10 + 50) / 2 each.
        assert_eq!((history[&Id(1)].heat, history[&Id(1)].score), (60.0, 60.0));
        assert_eq!(history[&Id(1)].recent_hits, [NOW - 10.0 * DAY_MS, NOW - 3.0 * DAY_MS]);
        assert_eq!(rank_frequent_channel_ids(&history, Some), [Id(2), Id(1)]);
    }

    #[test]
    fn keeps_a_hundred_and_ten() {
        let mut history = ChannelFrecencyHistory::new();
        for n in 0..101 {
            track_channel_use(&mut history, Id(n + 1), Some(NOW - 1000.0 + n as f64));
        }
        for _ in 0..12 {
            track_channel_use(&mut history, Id(5), Some(NOW));
        }
        cap_channel_frecency_history(&mut history);
        assert_eq!((history.len(), history.contains_key(&Id(1))), (100, false));
        assert_eq!((history[&Id(5)].hit_count, history[&Id(5)].recent_hits.len()), (13.0, 10));
    }

    #[test]
    fn merges_two_computers() {
        let entry = |total, uses: &[i64]| ChannelFrecencyWireEntry { total_uses: total, recent_uses_ms: uses.to_vec() };
        let now = NOW as i64;
        let mine = ChannelFrecencyWireUsage::from([(Id(1), entry(5.0, &[now - 2, now - 1])), (Id(2), entry(1.0, &[]))]);
        let theirs = ChannelFrecencyWireUsage::from([(Id(1), entry(3.0, &[now - 1, now])), (Id(3), entry(0.0, &[now]))]);
        let merged = merge_channel_frecency_wire_usage(&mine, &theirs, NOW);
        assert_eq!(merged, ChannelFrecencyWireUsage::from([(Id(1), entry(5.0, &[now - 2, now - 1, now]))]));
    }
}
