// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/webhook/state/Webhooks.ts and webhook/models/Webhook.ts

use crate::live::{on_news, News};
use crate::messaging::media_proxy_utils;
use crate::{users, User};
use base::constants::channel_constants::webhook_types;
use base::{wire, Id, Str};
use rx::{Obs, ObsMap};
use serde::Deserialize;
use std::rc::Rc;

pub use crate::invite::invites::FetchStatus;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct WebhookSourceGuild {
    pub id: Id,
    pub name: Str,
    pub icon: Option<Str>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct WebhookSourceChannel {
    pub id: Id,
    pub name: Str,
}

/// As the server sends it; the source's record has the same.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Webhook {
    pub id: Id,
    pub guild_id: Id,
    pub channel_id: Id,
    #[serde(default)]
    pub name: Str,
    #[serde(default)]
    pub avatar: Option<Str>,
    /// `webhook_types`
    #[serde(rename = "type", default = "incoming")]
    pub kind: u32,
    #[serde(default)]
    pub token: Option<Str>,
    #[serde(default)]
    pub source_guild: Option<WebhookSourceGuild>,
    #[serde(default)]
    pub source_channel: Option<WebhookSourceChannel>,
    pub user: wire::User,
}

fn incoming() -> u32 {
    webhook_types::INCOMING
}

impl Webhook {
    pub fn created_at(&self) -> f64 {
        self.id.timestamp()
    }
    pub fn is_channel_follower(&self) -> bool {
        self.kind == webhook_types::CHANNEL_FOLLOWER
    }
    pub fn webhook_url(&self) -> Option<Str> {
        self.token.as_ref().map(|token| media_proxy_utils::webhook_url(self.id, token))
    }
    pub fn creator(&self) -> Option<Rc<User>> {
        users().get_user(self.user.id)
    }
}

type All = indexmap::IndexMap<Id, Rc<Webhook>>;

#[derive(Default)]
pub struct WebhooksStore {
    webhooks: Obs<Rc<All>>,
    channel_webhooks: ObsMap<Id, Rc<[Id]>>,
    channel_guild_map: ObsMap<Id, Id>,
    channel_fetch_status: ObsMap<Id, FetchStatus>,
    guild_fetch_status: ObsMap<Id, FetchStatus>,
}

fn records(webhooks: &[Webhook]) -> Vec<Rc<Webhook>> {
    users().cache_users(webhooks.iter().map(|webhook| &webhook.user));
    webhooks.iter().cloned().map(Rc::new).collect()
}

impl WebhooksStore {
    pub fn get_webhook(&self, webhook_id: Id) -> Option<Rc<Webhook>> {
        self.webhooks.get().get(&webhook_id).cloned()
    }

    /// `None`: never asked for.
    pub fn get_channel_webhooks(&self, channel_id: Id) -> Option<Vec<Rc<Webhook>>> {
        let ids = self.channel_webhooks.get(&channel_id)?;
        let all = self.webhooks.get();
        Some(ids.iter().filter_map(|id| all.get(id).cloned()).collect())
    }

    pub fn get_guild_webhooks(&self, guild_id: Id) -> Vec<Rc<Webhook>> {
        self.webhooks.get().values().filter(|webhook| webhook.guild_id == guild_id).cloned().collect()
    }

    pub fn get_channel_fetch_status(&self, channel_id: Id) -> FetchStatus {
        self.channel_fetch_status.get(&channel_id).unwrap_or_default()
    }

    pub fn get_guild_fetch_status(&self, guild_id: Id) -> FetchStatus {
        self.guild_fetch_status.get(&guild_id).unwrap_or_default()
    }

    fn change(&self, change: impl FnOnce(&mut All)) {
        let mut next = (*self.webhooks.get_untracked()).clone();
        change(&mut next);
        self.webhooks.set(Rc::new(next));
    }

    fn ids_of(&self, channel_id: Id) -> Rc<[Id]> {
        rx::untracked(|| self.channel_webhooks.get(&channel_id)).unwrap_or_default()
    }

    pub fn handle_channel_webhooks_fetch_pending(&self, channel_id: Id) {
        self.channel_fetch_status.insert(channel_id, FetchStatus::Pending);
    }

    pub fn handle_channel_webhooks_fetch_success(&self, channel_id: Id, guild_id: Id, webhooks: &[Webhook]) {
        rx::batch(|| {
            let records = records(webhooks);
            let ids = records.iter().map(|record| record.id).collect();
            self.change(|all| {
                for id in self.ids_of(channel_id).iter() {
                    if all.get(id).is_some_and(|record| record.channel_id == channel_id) {
                        all.shift_remove(id);
                    }
                }
                all.extend(records.into_iter().map(|record| (record.id, record)));
            });
            self.channel_webhooks.insert(channel_id, ids);
            self.channel_guild_map.insert(channel_id, guild_id);
            self.channel_fetch_status.insert(channel_id, FetchStatus::Success);
            self.guild_fetch_status.insert(guild_id, FetchStatus::Idle);
        });
    }

    pub fn handle_channel_webhooks_fetch_error(&self, channel_id: Id) {
        self.channel_fetch_status.insert(channel_id, FetchStatus::Error);
    }

    pub fn handle_guild_webhooks_fetch_pending(&self, guild_id: Id) {
        self.guild_fetch_status.insert(guild_id, FetchStatus::Pending);
    }

    /// All there are in this community; channels without any are known to have none.
    pub fn handle_guild_webhooks_fetch_success(&self, guild_id: Id, webhooks: &[Webhook]) {
        rx::batch(|| {
            let records = records(webhooks);
            let mut buckets: indexmap::IndexMap<Id, Vec<Id>> = indexmap::IndexMap::new();
            for record in &records {
                buckets.entry(record.channel_id).or_default().push(record.id);
            }
            self.change(|all| {
                all.retain(|id, record| record.guild_id != guild_id || records.iter().any(|new| new.id == *id));
                all.extend(records.iter().map(|record| (record.id, record.clone())));
            });
            let all = self.webhooks.get_untracked();
            for channel_id in rx::untracked(|| self.channel_webhooks.keys()) {
                let is_here = rx::untracked(|| self.channel_guild_map.get(&channel_id)) == Some(guild_id);
                if !is_here || buckets.contains_key(&channel_id) {
                    continue;
                }
                let is_of = |record: &Rc<Webhook>| record.guild_id == guild_id && record.channel_id == channel_id;
                let still = |id: &&Id| all.get(*id).is_some_and(is_of);
                let left = self.ids_of(channel_id).iter().filter(still).copied().collect();
                self.channel_webhooks.insert(channel_id, left);
                self.channel_fetch_status.insert(channel_id, FetchStatus::Success);
            }
            for (channel_id, ids) in buckets {
                self.channel_webhooks.insert(channel_id, ids.into());
                self.channel_guild_map.insert(channel_id, guild_id);
                self.channel_fetch_status.insert(channel_id, FetchStatus::Success);
            }
            self.guild_fetch_status.insert(guild_id, FetchStatus::Success);
        });
    }

    pub fn handle_guild_webhooks_fetch_error(&self, guild_id: Id) {
        self.guild_fetch_status.insert(guild_id, FetchStatus::Error);
    }

    /// Also one that was changed.
    pub fn handle_webhook_create(&self, webhook: &Webhook) {
        rx::batch(|| {
            let Webhook { id, guild_id, channel_id, .. } = *webhook;
            self.change(|all| all.extend(records(std::slice::from_ref(webhook)).into_iter().map(|record| (id, record))));
            let ids = self.ids_of(channel_id);
            let ids = if ids.contains(&id) { ids } else { ids.iter().copied().chain([id]).collect() };
            self.channel_webhooks.insert(channel_id, ids);
            self.channel_guild_map.insert(channel_id, guild_id);
            self.channel_fetch_status.insert(channel_id, FetchStatus::Success);
            self.guild_fetch_status.insert(guild_id, FetchStatus::Idle);
        });
    }

    pub fn handle_webhook_delete(&self, webhook_id: Id, channel_id: Option<Id>, guild_id: Option<Id>) {
        let Some(record) = rx::untracked(|| self.get_webhook(webhook_id)) else { return };
        let channel_id = channel_id.unwrap_or(record.channel_id);
        rx::batch(|| {
            self.change(|all| drop(all.shift_remove(&webhook_id)));
            if rx::untracked(|| self.channel_webhooks.contains(&channel_id)) {
                let left = self.ids_of(channel_id).iter().filter(|id| **id != webhook_id).copied().collect();
                self.channel_webhooks.insert(channel_id, left);
            }
            self.guild_fetch_status.insert(guild_id.unwrap_or(record.guild_id), FetchStatus::Idle);
            self.channel_fetch_status.insert(channel_id, FetchStatus::Idle);
        });
    }

    /// Something about them changed: they are to be asked for again.
    pub fn handle_webhooks_update(&self, guild_id: Id, channel_id: Id) {
        rx::batch(|| {
            self.change(|all| all.retain(|_, record| record.guild_id != guild_id || record.channel_id != channel_id));
            self.channel_webhooks.remove(&channel_id);
            self.channel_guild_map.insert(channel_id, guild_id);
            self.channel_fetch_status.insert(channel_id, FetchStatus::Idle);
            self.guild_fetch_status.insert(guild_id, FetchStatus::Idle);
        });
    }

    pub fn handle_channel_delete(&self, channel_id: Id) {
        rx::batch(|| {
            self.change(|all| all.retain(|_, record| record.channel_id != channel_id));
            self.channel_webhooks.remove(&channel_id);
            self.channel_fetch_status.remove(&channel_id);
            if let Some(guild_id) = self.channel_guild_map.remove(&channel_id) {
                self.guild_fetch_status.insert(guild_id, FetchStatus::Idle);
            }
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        rx::batch(|| {
            self.change(|all| all.retain(|_, record| record.guild_id != guild_id));
            for channel_id in rx::untracked(|| self.channel_guild_map.keys()) {
                if rx::untracked(|| self.channel_guild_map.get(&channel_id)) == Some(guild_id) {
                    self.channel_webhooks.remove(&channel_id);
                    self.channel_guild_map.remove(&channel_id);
                    self.channel_fetch_status.remove(&channel_id);
                }
            }
            self.guild_fetch_status.remove(&guild_id);
        });
    }

    pub fn reset(&self) {
        rx::batch(|| {
            self.webhooks.set(Rc::default());
            self.channel_webhooks.clear();
            self.channel_guild_map.clear();
            self.channel_fetch_status.clear();
            self.guild_fetch_status.clear();
        });
    }
}

rx::store!(pub fn webhooks() -> WebhooksStore = WebhooksStore::default(););

pub fn start() {
    crate::app::resettable_states::register("Webhooks", || webhooks().reset());
    on_news(|news| match news {
        News::WebhooksChanged { guild_id, channel_id } => webhooks().handle_webhooks_update(*guild_id, *channel_id),
        News::ChannelGone(channel_id) => webhooks().handle_channel_delete(*channel_id),
        News::GuildGone { guild_id, .. } => webhooks().handle_guild_delete(*guild_id),
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_channels_and_communities() {
        let hook = |id: u64, channel: u64| -> Webhook {
            serde_json::from_value(serde_json::json!({
                "id": id.to_string(), "guild_id": "1", "channel_id": channel.to_string(), "name": "h",
                "user": {"id": "9", "username": "a"},
            }))
            .unwrap()
        };
        let store = webhooks();
        let numbers = |all: Vec<Rc<Webhook>>| all.iter().map(|hook| hook.id.0).collect::<Vec<_>>();
        let ids = |channel| store.get_channel_webhooks(Id(channel)).map(numbers);
        store.handle_channel_webhooks_fetch_success(Id(10), Id(1), &[hook(100, 10), hook(101, 10)]);
        store.handle_webhook_create(&hook(110, 11));
        store.handle_guild_webhooks_fetch_success(Id(1), &[hook(110, 11), hook(111, 11)]);
        assert_eq!((ids(10), ids(11), ids(12)), (Some(vec![]), Some(vec![110, 111]), None));
        assert_eq!(store.get_guild_fetch_status(Id(1)), FetchStatus::Success);
        store.handle_webhook_delete(Id(110), None, None);
        assert_eq!((ids(11), store.get_channel_fetch_status(Id(11))), (Some(vec![111]), FetchStatus::Idle));
        store.handle_webhooks_update(Id(1), Id(11));
        assert!(ids(11).is_none() && store.get_guild_webhooks(Id(1)).is_empty());
        store.handle_guild_delete(Id(1));
        assert_eq!((ids(10), store.get_guild_fetch_status(Id(1))), (None, FetchStatus::Idle));
    }
}
