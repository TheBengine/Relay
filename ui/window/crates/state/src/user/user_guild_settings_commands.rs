// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/user/commands/UserGuildSettingsCommands.ts

use crate::member::guild_members::later::{after, promise, spawn, Resolver};
use crate::user::guild_settings_write_journal::{merge_guild_settings, record_guild_settings_write};
use crate::user::user_guild_settings::ChannelOverride;
use crate::member::guild_members::waits;
use crate::user_guild_settings;
use base::constants::notification_constants::message_notifications;
use base::wire::{self, Field, UserGuildSettings};
use base::Id;
use host::log::Logger;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::hash::Hash;
use view::Timer;

static LOGGER: Logger = Logger::new("UserGuildSettingsCommands");
const BULK_PERSIST_DELAY_MS: i32 = 350;
const PERSIST_DELAY_MS: i32 = 3000;

type Overrides = BTreeMap<Id, wire::ChannelOverride>;

thread_local! {
    static PENDING_UPDATES: RefCell<FxHashMap<Id, Option<Timer>>> = RefCell::default();
    static PENDING_PAYLOADS: RefCell<FxHashMap<Id, UserGuildSettings>> = RefCell::default();
    static BULK_QUEUE: RefCell<VecDeque<Id>> = const { RefCell::new(VecDeque::new()) };
    static BULK_RUNS: Cell<bool> = const { Cell::new(false) };
    static BULK_WAITERS: RefCell<Vec<Resolver<()>>> = const { RefCell::new(Vec::new()) };
}

fn get_update_key(guild_id: Option<Id>) -> Id {
    guild_id.unwrap_or(Id::ME)
}

fn unique<T: Copy + Eq + Hash>(ids: &[T]) -> Vec<T> {
    let mut seen = FxHashSet::default();
    ids.iter().copied().filter(|id| seen.insert(*id)).collect()
}

fn add_pending_payload(key: Id, updates: &UserGuildSettings) {
    record_guild_settings_write(key, updates);
    PENDING_PAYLOADS.with_borrow_mut(|payloads| {
        let pending = payloads.entry(key).or_default();
        *pending = merge_guild_settings(pending, updates);
    });
}

fn clear_pending_timer(key: Id) {
    let timer = PENDING_UPDATES.with_borrow_mut(|pending| pending.remove(&key));
    drop(timer);
}

fn current_overrides(guild_id: Option<Id>) -> Overrides {
    let settings = user_guild_settings().get_settings_for_scope(guild_id);
    settings.channel_overrides.iter().map(|(id, one)| (*id, one.to_wire())).collect()
}

fn default_channel_override(guild_id: Option<Id>, channel_id: Id, updates: &wire::ChannelOverride) -> wire::ChannelOverride {
    let current = user_guild_settings().get_channel_override(guild_id, channel_id);
    current.unwrap_or_else(|| ChannelOverride::new(channel_id)).with_updates(updates).to_wire()
}

fn commit_channel_overrides(guild_id: Option<Id>, overrides: Overrides, persist_immediately: bool) {
    let is_empty = overrides.is_empty();
    let mut updates =
        UserGuildSettings { channel_overrides: Field::Is(wire::ChannelOverrides(overrides)), ..Default::default() };
    user_guild_settings().update_guild_settings(guild_id, &updates);
    if is_empty {
        updates.channel_overrides = Field::Null;
    }
    schedule_update(guild_id, &updates, persist_immediately);
}

async fn flush_pending_update(key: Id) {
    clear_pending_timer(key);
    let Some(payload) = PENDING_PAYLOADS.with_borrow_mut(|payloads| payloads.remove(&key)) else { return };
    LOGGER.debug(format!("Persisting settings update for guild {key}"));
    // `@me` names the settings of direct messages in the path too.
    match host::http::patch(format!("/users/@me/guilds/{key}/settings")).json(&payload).done().await {
        Ok(()) => LOGGER.debug(format!("Successfully updated settings for guild {key}")),
        Err(error) => LOGGER.error(format!("Failed to update settings for guild {key}: {}", error.message)),
    }
}

fn enqueue_bulk_flush(key: Id) {
    clear_pending_timer(key);
    BULK_QUEUE.with_borrow_mut(|queue| queue.push_back(key));
    if BULK_RUNS.replace(true) {
        return;
    }
    spawn(async {
        while let Some(key) = BULK_QUEUE.with_borrow_mut(|queue| queue.pop_front()) {
            flush_pending_update(key).await;
            host::timers::sleep(BULK_PERSIST_DELAY_MS).await;
        }
        BULK_RUNS.set(false);
        for waiter in BULK_WAITERS.take() {
            waiter.resolve(());
        }
    });
}

fn schedule_update(guild_id: Option<Id>, updates: &UserGuildSettings, persist_immediately: bool) {
    let key = get_update_key(guild_id);
    add_pending_payload(key, updates);
    clear_pending_timer(key);
    if persist_immediately {
        spawn(flush_pending_update(key));
        return;
    }
    let timer = after(PERSIST_DELAY_MS, move || spawn(flush_pending_update(key)));
    PENDING_UPDATES.with_borrow_mut(|pending| pending.insert(key, timer));
    LOGGER.debug(format!("Scheduled coalesced settings update for guild {key} in 3 seconds"));
}

pub async fn flush_pending_guild_settings() {
    let keys: Vec<Id> = PENDING_UPDATES.with_borrow(|pending| pending.keys().copied().collect());
    let mut answers = Vec::new();
    for key in keys {
        clear_pending_timer(key);
        let (done, answer) = promise();
        spawn(async move {
            flush_pending_update(key).await;
            done.resolve(());
        });
        answers.push(answer);
    }
    for answer in answers {
        answer.await;
    }
    if BULK_RUNS.get() {
        let (done, answer) = promise();
        BULK_WAITERS.with_borrow_mut(|waiters| waiters.push(done));
        answer.await;
    }
}

pub fn update_guild_settings(guild_id: Option<Id>, updates: &UserGuildSettings, persist_immediately: bool) {
    user_guild_settings().update_guild_settings(guild_id, updates);
    schedule_update(guild_id, updates, persist_immediately);
}

pub fn bulk_update_guild_settings(guild_ids: &[Option<Id>], updates: &UserGuildSettings) {
    rx::batch(|| {
        for guild_id in unique(guild_ids) {
            user_guild_settings().update_guild_settings(guild_id, updates);
            let key = get_update_key(guild_id);
            add_pending_payload(key, updates);
            enqueue_bulk_flush(key);
        }
    });
}

pub fn toggle_hide_muted_channels(guild_id: Option<Id>) {
    let hidden = user_guild_settings().get_settings_for_scope(guild_id).hide_muted_channels;
    update_guild_settings(guild_id, &UserGuildSettings { hide_muted_channels: Field::Is(!hidden), ..Default::default() }, false);
}

/// Without an override the channel's own settings are taken away.
pub fn update_channel_override(
    guild_id: Option<Id>,
    channel_id: Id,
    over: Option<&wire::ChannelOverride>,
    persist_immediately: bool,
) {
    bulk_update_channel_overrides(guild_id, &[channel_id], over, persist_immediately);
}

pub fn bulk_update_channel_overrides(
    guild_id: Option<Id>,
    channel_ids: &[Id],
    over: Option<&wire::ChannelOverride>,
    persist_immediately: bool,
) {
    let channel_ids = unique(channel_ids);
    if channel_ids.is_empty() {
        return;
    }
    let mut overrides = current_overrides(guild_id);
    for channel_id in channel_ids {
        match over {
            Some(updates) => overrides.insert(channel_id, default_channel_override(guild_id, channel_id, updates)),
            None => overrides.remove(&channel_id),
        };
    }
    commit_channel_overrides(guild_id, overrides, persist_immediately);
}

pub fn toggle_channel_collapsed(guild_id: Option<Id>, channel_id: Id) {
    let collapsed = user_guild_settings().is_channel_section_collapsed(guild_id, channel_id);
    let updates = wire::ChannelOverride { collapsed: Field::Is(!collapsed), ..Default::default() };
    update_channel_override(guild_id, channel_id, Some(&updates), false);
}

pub fn update_message_notifications(guild_id: Option<Id>, level: i64, channel_id: Option<Id>, persist_immediately: bool) {
    let message_notifications = Field::Is(level);
    if let Some(channel_id) = channel_id {
        let updates = wire::ChannelOverride { message_notifications, ..Default::default() };
        update_channel_override(guild_id, channel_id, Some(&updates), persist_immediately);
    } else {
        update_guild_settings(guild_id, &UserGuildSettings { message_notifications, ..Default::default() }, persist_immediately);
    }
}

pub fn update_unread_badges_level(guild_id: Option<Id>, level: Option<i64>, channel_id: Option<Id>, persist_immediately: bool) {
    if !rx::untracked(|| waits::unread_badge_customization_enabled()) {
        return;
    }
    let unread_badges = level.and_then(|level| u32::try_from(level).ok()).into();
    if let Some(channel_id) = channel_id {
        let updates = wire::ChannelOverride { unread_badges, ..Default::default() };
        update_channel_override(guild_id, channel_id, Some(&updates), persist_immediately);
    } else {
        update_guild_settings(guild_id, &UserGuildSettings { unread_badges, ..Default::default() }, persist_immediately);
    }
}

pub fn toggle_all_categories_collapsed(guild_id: Option<Id>, category_ids: &[Id]) {
    let category_ids = unique(category_ids);
    if category_ids.is_empty() {
        return;
    }
    let collapsed = !category_ids.iter().all(|id| user_guild_settings().is_channel_section_collapsed(guild_id, *id));
    let updates = wire::ChannelOverride { collapsed: Field::Is(collapsed), ..Default::default() };
    rx::batch(|| {
        for category_id in &category_ids {
            user_guild_settings().update_channel_override(guild_id, *category_id, &updates);
        }
    });
    let mut overrides = current_overrides(guild_id);
    for category_id in category_ids {
        let one = overrides.entry(category_id).or_insert_with(|| ChannelOverride::new(category_id).to_wire());
        one.collapsed = Field::Is(collapsed);
        one.message_notifications = Field::Is(one.message_notifications.or(message_notifications::INHERIT));
        one.flags = Field::Absent;
    }
    let updates = UserGuildSettings { channel_overrides: Field::Is(wire::ChannelOverrides(overrides)), ..Default::default() };
    schedule_update(guild_id, &updates, false);
}
