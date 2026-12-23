// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelFrecency.ts

use crate::channel::channel_frecency_calculator::*;
use crate::threads::thread_action_rules::is_sync_excluded_channel_id;
use crate::{channels, guilds, initialization, navigation, thread_guilds};
use base::{Id, Str};
use host::storage::app as storage;
use host::synced::preferences::{ChannelFrecencyEntry as SyncedEntry, ChannelFrecencyState};
use host::synced::{field, synced_field};
use rx::{untracked, ObsMap};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

const FRECENCY_REFRESH_INTERVAL_MS: i32 = 3_600_000;
const FRECENCY_SYNC_DEBOUNCE_MS: i32 = 1_500;
const LOCAL_STORAGE_KEY: &str = "ChannelFrecencyLocal";
const THREAD_GUILDS_STORAGE_KEY: &str = "ChannelFrecencyThreadGuilds";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Selection {
    guild_id: Option<Id>,
    channel_id: Id,
    timestamp: f64,
}

/// How often and how lately channels and communities were opened.
#[derive(Default)]
pub struct ChannelFrecencyStore {
    use_log: ObsMap<Id, ChannelFrecencyEntry>,
    /// Threads and forums, which are not synced.
    local_use_log: ObsMap<Id, ChannelFrecencyEntry>,
    last_channel_id: Cell<Option<Id>>,
    last_guild_id: Cell<Option<Id>>,
    deferred_selections: RefCell<Vec<Selection>>,
}

/// Which communities had threads when the window was last open; read before the server said it.
fn remembered_thread_guild_ids() -> HashSet<Id> {
    storage().get_json::<Vec<Id>>(THREAD_GUILDS_STORAGE_KEY).unwrap_or_default().into_iter().collect()
}

fn remember_thread_guild_ids(guild_ids: &[Id]) {
    if remembered_thread_guild_ids() == guild_ids.iter().copied().collect() {
        return;
    }
    if guild_ids.is_empty() {
        storage().remove(THREAD_GUILDS_STORAGE_KEY);
    } else {
        storage().set_json(THREAD_GUILDS_STORAGE_KEY, guild_ids);
    }
}

/// 17 to 19 digits.
fn is_trackable_id(id: Id) -> bool {
    (10_u64.pow(16)..10_u64.pow(19)).contains(&id.0)
}

fn is_channel_type_pending(guild_id: Option<Id>, channel_id: Option<Id>) -> bool {
    let (Some(guild_id), Some(channel_id)) = (guild_id, channel_id) else { return false };
    if guild_id == Id::ME || !is_trackable_id(channel_id) {
        return false;
    }
    let has_threads = if initialization().has_completed_initial_load() {
        thread_guilds().is_active(guild_id)
    } else {
        remembered_thread_guild_ids().contains(&guild_id)
    };
    has_threads && channels().get_channel(channel_id).is_none()
}

fn resolve_frecency_record_id(key: Id) -> Option<Id> {
    let known = guilds().get_guild(key).is_some() || channels().get_channel(key).is_some();
    known.then_some(key).or_else(|| {
        let private = channels().get_private_channels();
        let with_person = private.iter().find(|channel| channel.is_dm() && channel.recipient_ids.contains(&key));
        with_person.map(|channel| channel.id)
    })
}

fn to_message(usage: ChannelFrecencyWireUsage) -> ChannelFrecencyState {
    let entry = |entry: ChannelFrecencyWireEntry| SyncedEntry {
        total_uses: entry.total_uses as u32,
        recent_uses_ms: entry.recent_uses_ms,
        ..Default::default()
    };
    let usage = usage.into_iter().map(|(key, value)| (Str::from(key.to_string()), entry(value))).collect();
    ChannelFrecencyState { usage, ..Default::default() }
}

fn from_message(message: &ChannelFrecencyState) -> ChannelFrecencyWireUsage {
    let entry = |entry: &SyncedEntry| ChannelFrecencyWireEntry {
        total_uses: f64::from(entry.total_uses),
        recent_uses_ms: entry.recent_uses_ms.clone(),
    };
    message.usage.iter().filter_map(|(key, value)| Some((Id::parse(key)?, entry(value)))).collect()
}

fn history(of: &ObsMap<Id, ChannelFrecencyEntry>) -> ChannelFrecencyHistory {
    of.with_all(|all| all.iter().map(|(key, entry)| (*key, entry.clone())).collect())
}

impl ChannelFrecencyStore {
    pub fn frequent_ids(&self) -> Vec<Id> {
        let mut all = history(&self.use_log);
        all.extend(history(&self.local_use_log));
        rank_frequent_channel_ids(&all, resolve_frecency_record_id)
    }

    pub fn score_for(&self, id: Id) -> f64 {
        self.use_log.get(&id).or_else(|| self.local_use_log.get(&id)).map_or(0.0, |entry| entry.heat)
    }

    pub fn record_use(&'static self, key: Id, timestamp: Option<f64>) {
        let log = if untracked(|| is_sync_excluded_channel_id(Some(key))) {
            self.persist_local();
            &self.local_use_log
        } else {
            &self.use_log
        };
        let mut history = untracked(|| history(log));
        track_channel_use(&mut history, key, timestamp);
        cap_channel_frecency_history(&mut history);
        compute_channel_frecency(&mut history, base::time::now());
        log.replace(history);
    }

    /// Something was opened, on screen or by voice (whoever runs calls tells it).
    pub fn record_selection(&'static self, guild_id: Option<Id>, channel_id: Option<Id>) {
        rx::batch(|| {
            let loaded = untracked(|| initialization().has_completed_initial_load());
            if loaded {
                self.flush_deferred_selections();
            }
            if channel_id != self.last_channel_id.get() {
                if !untracked(|| is_channel_type_pending(guild_id, channel_id)) {
                    self.last_channel_id.set(channel_id);
                    if let Some(channel_id) = channel_id.filter(|id| is_trackable_id(*id)) {
                        self.record_use(channel_id, None);
                    }
                } else if let Some(channel_id) = channel_id.filter(|_| !loaded) {
                    self.last_channel_id.set(Some(channel_id));
                    let selection = Selection { guild_id, channel_id, timestamp: base::time::now() };
                    self.deferred_selections.borrow_mut().push(selection);
                }
            }
            let selected_guild_id = guild_id.filter(|id| *id != Id::ME);
            if selected_guild_id != self.last_guild_id.get() {
                self.last_guild_id.set(selected_guild_id);
                if let Some(guild_id) = selected_guild_id.filter(|id| is_trackable_id(*id)) {
                    self.record_use(guild_id, None);
                }
            }
        });
    }

    pub fn handle_logout(&self) {
        let deferred = self.deferred_selections.take();
        if deferred.last().is_some_and(|last| Some(last.channel_id) == self.last_channel_id.get()) {
            self.last_channel_id.set(None);
        }
    }

    fn flush_deferred_selections(&'static self) {
        let selections = self.deferred_selections.take();
        for (index, selection) in selections.iter().enumerate() {
            if untracked(|| channels().get_channel(selection.channel_id)).is_some() {
                self.record_use(selection.channel_id, Some(selection.timestamp));
            } else if index + 1 == selections.len()
                && Some(selection.channel_id) == self.last_channel_id.get()
                && untracked(|| is_channel_type_pending(selection.guild_id, Some(selection.channel_id)))
            {
                self.last_channel_id.set(None);
            }
        }
    }

    fn persist_local(&'static self) {
        host::storage::persist(LOCAL_STORAGE_KEY).field("localUseLog", &self.local_use_log).start();
    }

    fn refresh_history(&self) {
        let now = base::time::now();
        for log in [&self.use_log, &self.local_use_log] {
            log.replace(restore_channel_frecency_history(untracked(|| history(log)), now));
        }
    }
}

rx::store!(pub fn channel_frecency() -> ChannelFrecencyStore = ChannelFrecencyStore::default(););

pub fn start() {
    let store = channel_frecency();
    if storage().get(LOCAL_STORAGE_KEY).is_some() {
        store.persist_local();
    }
    synced_field(
        field::CHANNEL_FRECENCY,
        store,
        |store| to_message(channel_frecency_history_to_wire(&history(&store.use_log))),
        |store, message| {
            store.use_log.replace(channel_frecency_history_from_wire(&from_message(message), base::time::now()));
        },
    )
    .debounce_ms(FRECENCY_SYNC_DEBOUNCE_MS)
    .merge_remote(|local, incoming| {
        to_message(merge_channel_frecency_wire_usage(&from_message(local), &from_message(incoming), base::time::now()))
    })
    .start();
    store.refresh_history();
    std::mem::forget(host::timers::Timer::every(FRECENCY_REFRESH_INTERVAL_MS, || store.refresh_history()));
    let at = || {
        let (guild_id, channel_id) = (navigation().guild_id(), navigation().channel_id());
        (guild_id, channel_id, is_channel_type_pending(guild_id, channel_id))
    };
    let (guild_id, channel_id, _) = untracked(at);
    store.record_selection(guild_id, channel_id);
    rx::reaction(at, |(guild_id, channel_id, _), _| store.record_selection(guild_id, channel_id)).forever();
    rx::reaction(
        || initialization().has_completed_initial_load(),
        |loaded, _| {
            if loaded {
                store.flush_deferred_selections();
            }
        },
    )
    .forever();
    let with_threads = || initialization().has_completed_initial_load().then(|| thread_guilds().guild_ids());
    let remember = |guild_ids: Option<Vec<Id>>| {
        if let Some(guild_ids) = guild_ids {
            remember_thread_guild_ids(&guild_ids);
        }
    };
    remember(untracked(with_threads));
    rx::reaction(with_threads, move |guild_ids, _| remember(guild_ids)).forever();
}
