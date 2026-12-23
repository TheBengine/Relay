// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/invite/state/Invites.ts

use crate::app::endpoints;
use crate::channel::shared_work::{LogError, SharedWork};
use base::constants::channel_constants::invite_types;
use base::{wire::Invite, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use host::storage::app as storage;
use host::timers::Timer;
use indexmap::IndexMap;
use rx::{untracked, Obs, ObsMap};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("Invites");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FetchStatus {
    #[default]
    Idle,
    Pending,
    Success,
    Error,
}

#[derive(Clone, Debug, Default)]
pub struct InviteSlot {
    pub loading: bool,
    pub error: Option<Error>,
    pub data: Option<Rc<Invite>>,
}
impl PartialEq for InviteSlot {
    fn eq(&self, other: &Self) -> bool {
        let same_data = match (&self.data, &other.data) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        self.loading == other.loading && self.error.is_none() && other.error.is_none() && same_data
    }
}

const SETTIMEOUT_LIMIT_MS: f64 = i32::MAX as f64;
const PREVIEW_STORAGE_KEY: &str = "Invites:previews";
const PREVIEW_LIMIT: usize = 100;
const PREVIEW_MAX_AGE_MS: f64 = 14.0 * 24.0 * 60.0 * 60.0 * 1000.0;

/// `key` is the server's identity, a zero character and the code. There is one server here, so only the code counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredPreview {
    key: Str,
    saved_at: f64,
    invite: Rc<Invite>,
}

type Previews = IndexMap<Str, StoredPreview>;
type Invitations = Rc<[Rc<Invite>]>;

fn expired(invite: &Invite, at: f64) -> bool {
    invite.expires_at.value().is_some_and(|end| end.ms() <= at)
}

fn read_stored_previews() -> Previews {
    let stored = storage().get_json::<Vec<serde_json::Value>>(PREVIEW_STORAGE_KEY).unwrap_or_default();
    let at = base::time::now();
    let previews = stored.into_iter().filter_map(|entry| serde_json::from_value::<StoredPreview>(entry).ok());
    previews
        .filter(|entry| at - entry.saved_at <= PREVIEW_MAX_AGE_MS && !expired(&entry.invite, at))
        .filter_map(|entry| Some((Str::from(entry.key.split_once('\0')?.1.to_owned()), entry)))
        .collect()
}

fn with_invite(list: &[Rc<Invite>], invite: &Rc<Invite>) -> Invitations {
    let mut next = list.to_vec();
    let mut replaced = false;
    for existing in next.iter_mut().filter(|existing| existing.code == invite.code) {
        *existing = invite.clone();
        replaced = true;
    }
    if !replaced {
        next.push(invite.clone());
    }
    next.into()
}

fn union_by_code(a: &[Rc<Invite>], b: &[Rc<Invite>]) -> Vec<Rc<Invite>> {
    let all: IndexMap<Str, Rc<Invite>> = a.iter().chain(b).map(|invite| (invite.code.clone(), invite.clone())).collect();
    all.into_values().collect()
}

/// Invitations by code, and those of channels and communities. The source's `target` (which server) is left out.
#[derive(Default)]
pub struct InvitesStore {
    invite_slots: ObsMap<Str, InviteSlot>,
    pending_requests: RefCell<HashMap<Str, SharedWork<Result<Rc<Invite>, Error>>>>,
    channel_invite_cache: ObsMap<Id, Invitations>,
    channel_fetch_status: ObsMap<Id, FetchStatus>,
    guild_invite_cache: ObsMap<Id, Invitations>,
    guild_fetch_status: ObsMap<Id, FetchStatus>,
    expiry_timers: RefCell<HashMap<Str, Timer>>,
    previews: Obs<Previews>,
}

impl InvitesStore {
    /// `channelInvites.get(channelId)`: without those that ran out.
    pub fn channel_invites(&self, channel_id: Id) -> Option<Vec<Rc<Invite>>> {
        Self::not_expired(&self.channel_invite_cache, channel_id)
    }
    /// `guildInvites.get(guildId)`
    pub fn guild_invites(&self, guild_id: Id) -> Option<Vec<Rc<Invite>>> {
        Self::not_expired(&self.guild_invite_cache, guild_id)
    }
    fn not_expired(cache: &ObsMap<Id, Invitations>, id: Id) -> Option<Vec<Rc<Invite>>> {
        let at = base::time::now();
        cache.get(&id).map(|list| list.iter().filter(|invite| !expired(invite, at)).cloned().collect())
    }

    pub fn get_invite(&self, code: &str) -> Option<InviteSlot> {
        let slot = self.invite_slots.get(&Str::from(code.to_owned()));
        let now = base::time::now();
        if slot.as_ref().is_none_or(|slot| slot.loading) {
            let preview = self.previews.with(|previews| previews.get(code).map(|preview| preview.invite.clone()));
            if let Some(invite) = preview.filter(|invite| !expired(invite, now)) {
                return Some(InviteSlot { data: Some(invite), ..Default::default() });
            }
        }
        slot.filter(|slot| !slot.data.as_ref().is_some_and(|invite| expired(invite, now)))
    }

    pub fn is_preview_only(&self, code: &str) -> bool {
        !self.invite_slots.contains(&Str::from(code.to_owned())) && self.has_preview(code)
    }
    fn has_preview(&self, code: &str) -> bool {
        self.previews.with(|previews| previews.contains_key(code))
    }

    pub fn reload_previews(&self) {
        self.previews.set(read_stored_previews());
    }

    fn remember_preview(&self, code: &Str, invite: Option<Rc<Invite>>) {
        let mut next = self.previews.get_untracked();
        let old = next.shift_remove(code);
        if let Some(invite) = invite {
            // The other window looks for the key with the identity of the server in front.
            let known = old.as_ref().or(next.values().next()).and_then(|preview| preview.key.split_once('\0'));
            let key = format!("{}\0{code}", known.map(|(identity, _)| identity).unwrap_or_default());
            next.insert(code.clone(), StoredPreview { key: key.into(), saved_at: base::time::now(), invite });
        }
        let over = next.len().saturating_sub(PREVIEW_LIMIT);
        next.drain(..over);
        if next.is_empty() {
            storage().remove(PREVIEW_STORAGE_KEY);
        } else {
            storage().set_json(PREVIEW_STORAGE_KEY, &next.values().collect::<Vec<_>>());
        }
        self.previews.set(next);
    }

    pub fn get_channel_invites_fetch_status(&self, channel_id: Id) -> FetchStatus {
        self.channel_fetch_status.get(&channel_id).unwrap_or_default()
    }
    pub fn get_guild_invites_fetch_status(&self, guild_id: Id) -> FetchStatus {
        self.guild_fetch_status.get(&guild_id).unwrap_or_default()
    }

    fn drop_timer(&self, code: &str) {
        let timer = self.expiry_timers.borrow_mut().remove(code);
        drop(timer);
    }

    fn arm_timer(&self, invite: &Rc<Invite>) {
        self.drop_timer(&invite.code);
        let Some(end) = invite.expires_at.value() else { return };
        let remaining = end.ms() - base::time::now();
        if remaining <= 0.0 {
            self.handle_invite_delete(&invite.code);
            return;
        }
        let again = invite.clone();
        let timer = Timer::after(remaining.min(SETTIMEOUT_LIMIT_MS) as i32, move || invites().arm_timer(&again));
        self.expiry_timers.borrow_mut().insert(invite.code.clone(), timer);
    }

    fn filter_alive(&self, invite: &Rc<Invite>) -> Option<Rc<Invite>> {
        if expired(invite, base::time::now()) {
            self.handle_invite_delete(&invite.code);
            return None;
        }
        self.arm_timer(invite);
        Some(invite.clone())
    }

    pub fn reset(&self) {
        let timers = self.expiry_timers.take();
        drop(timers);
        self.pending_requests.borrow_mut().clear();
        rx::batch(|| {
            self.invite_slots.clear();
            self.channel_invite_cache.clear();
            self.channel_fetch_status.clear();
            self.guild_invite_cache.clear();
            self.guild_fetch_status.clear();
        });
    }

    /// When the account is there again, what failed in between may be asked for once more.
    pub fn drop_failed_invite_slots(&self) {
        let failed: Vec<Str> = self
            .invite_slots
            .with_all(|slots| slots.iter().filter(|(_, slot)| slot.error.is_some()).map(|(code, _)| code.clone()).collect());
        rx::batch(|| failed.iter().for_each(|code| drop(self.invite_slots.remove(code))));
    }

    pub async fn fetch_invite(&'static self, code: &str) -> Result<Rc<Invite>, Error> {
        let inflight = self.pending_requests.borrow().get(code).cloned();
        if let Some(inflight) = inflight {
            return inflight.wait().await;
        }
        let cached = untracked(|| self.invite_slots.get(&Str::from(code.to_owned()))).and_then(|slot| slot.data);
        if let Some(cached) = cached.filter(|invite| !expired(invite, base::time::now())) {
            return Ok(cached);
        }
        let code = Str::from(code.to_owned());
        self.invite_slots.insert_always(code.clone(), InviteSlot { loading: true, ..Default::default() });
        let asked = code.clone();
        let request = SharedWork::start(async move {
            LOGGER.debug(format!("Fetching invite with code {asked}"));
            let answer = http::get(endpoints::invite(&asked)).send::<Invite>().await.map(Rc::new);
            let answer = answer.or_log(LOGGER, format!("Failed to fetch invite with code {asked}"));
            rx::batch(|| self.settle(&asked, answer))
        });
        self.pending_requests.borrow_mut().insert(code, request.clone());
        request.wait().await
    }

    fn settle(&self, code: &Str, answer: Result<Rc<Invite>, Error>) -> Result<Rc<Invite>, Error> {
        self.pending_requests.borrow_mut().remove(code);
        let error = match answer {
            Ok(fetched) => {
                let alive = self.filter_alive(&fetched);
                self.remember_preview(code, alive.clone());
                if alive.is_some() {
                    self.invite_slots.insert_always(code.clone(), InviteSlot { data: alive, ..Default::default() });
                    return Ok(fetched);
                }
                LOGGER.error(format!("Invite {code} expired before it could be cached"));
                Error::default()
            }
            Err(error) => error,
        };
        if untracked(|| self.has_preview(code)) {
            if !(400..500).contains(&error.status) {
                self.invite_slots.remove(code);
                return Err(error);
            }
            self.remember_preview(code, None);
        }
        let slot = InviteSlot { error: Some(error.clone()), ..Default::default() };
        self.invite_slots.insert_always(code.clone(), slot);
        Err(error)
    }

    fn fetched(&self, cache: &ObsMap<Id, Invitations>, status: &ObsMap<Id, FetchStatus>, id: Id, invites: &[Invite]) {
        let invites: Vec<Rc<Invite>> = invites.iter().cloned().map(Rc::new).collect();
        rx::batch(|| {
            let merged = union_by_code(&untracked(|| cache.get(&id)).unwrap_or_default(), &invites);
            let alive: Invitations = merged.iter().filter_map(|invite| self.filter_alive(invite)).collect();
            cache.insert_always(id, alive);
            status.insert(id, FetchStatus::Success);
        });
    }

    pub fn handle_channel_invites_fetch_pending(&self, channel_id: Id) {
        self.channel_fetch_status.insert(channel_id, FetchStatus::Pending);
    }
    pub fn handle_channel_invites_fetch_success(&self, channel_id: Id, invites: &[Invite]) {
        self.fetched(&self.channel_invite_cache, &self.channel_fetch_status, channel_id, invites);
    }
    pub fn handle_channel_invites_fetch_error(&self, channel_id: Id) {
        self.channel_fetch_status.insert(channel_id, FetchStatus::Error);
    }
    pub fn handle_guild_invites_fetch_pending(&self, guild_id: Id) {
        self.guild_fetch_status.insert(guild_id, FetchStatus::Pending);
    }
    pub fn handle_guild_invites_fetch_success(&self, guild_id: Id, invites: &[Invite]) {
        self.fetched(&self.guild_invite_cache, &self.guild_fetch_status, guild_id, invites);
    }
    pub fn handle_guild_invites_fetch_error(&self, guild_id: Id) {
        self.guild_fetch_status.insert(guild_id, FetchStatus::Error);
    }

    pub fn handle_invite_create(&self, invite: &Invite) {
        rx::batch(|| {
            let Some(alive) = self.filter_alive(&Rc::new(invite.clone())) else { return };
            let add = |cache: &ObsMap<Id, Invitations>, status: &ObsMap<Id, FetchStatus>, id: Id| {
                cache.insert_always(id, with_invite(&untracked(|| cache.get(&id)).unwrap_or_default(), &alive));
                status.insert(id, FetchStatus::Success);
            };
            if let Some(channel) = alive.channel.value() {
                add(&self.channel_invite_cache, &self.channel_fetch_status, channel.id);
            }
            if let Some(guild) = alive.guild.value().filter(|_| alive.r#type == invite_types::GUILD) {
                add(&self.guild_invite_cache, &self.guild_fetch_status, guild.id);
            }
            self.invite_slots.insert_always(alive.code.clone(), InviteSlot { data: Some(alive), ..Default::default() });
        });
    }

    pub fn handle_invite_delete(&self, invite_code: &str) {
        let code = Str::from(invite_code.to_owned());
        self.drop_timer(invite_code);
        rx::batch(|| {
            if untracked(|| self.has_preview(invite_code)) {
                self.remember_preview(&code, None);
            }
            self.invite_slots.remove(&code);
            for cache in [&self.channel_invite_cache, &self.guild_invite_cache] {
                for id in untracked(|| cache.keys()) {
                    let list = untracked(|| cache.get(&id)).unwrap_or_default();
                    if list.iter().any(|invite| invite.code == invite_code) {
                        cache.insert_always(id, list.iter().filter(|invite| invite.code != invite_code).cloned().collect());
                    }
                }
            }
        });
    }

    fn forget(&self, cache: &ObsMap<Id, Invitations>, status: &ObsMap<Id, FetchStatus>, id: Id) {
        rx::batch(|| {
            for invite in cache.remove(&id).unwrap_or_default().iter() {
                self.drop_timer(&invite.code);
            }
            status.remove(&id);
        });
    }

    pub fn handle_channel_delete(&self, channel_id: Id) {
        self.forget(&self.channel_invite_cache, &self.channel_fetch_status, channel_id);
    }
    pub fn handle_guild_delete(&self, guild_id: Id) {
        self.forget(&self.guild_invite_cache, &self.guild_fetch_status, guild_id);
    }
}

rx::store!(pub fn invites() -> InvitesStore = InvitesStore::default(););

pub fn start() {
    invites().reload_previews();
    storage().on_scope_change(|_| invites().reload_previews()).forever();
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::{Channel, Field, When};

    fn invite(code: &'static str, channel: u64) -> Invite {
        let channel = Field::Is(Channel { id: Id(channel), ..Default::default() });
        Invite { code: code.into(), channel, ..Default::default() }
    }

    #[test]
    fn follows_what_is_made_and_deleted() {
        let store = invites();
        store.handle_invite_create(&invite("a", 1));
        store.handle_invite_create(&invite("b", 1));
        store.handle_invite_create(&Invite { uses: Field::Is(3), ..invite("a", 1) });
        let list = store.channel_invites(Id(1)).unwrap();
        assert_eq!((list.len(), list[0].uses.value()), (2, Some(&3)));
        assert_eq!(store.get_channel_invites_fetch_status(Id(1)), FetchStatus::Success);
        store.handle_invite_delete("a");
        assert!(store.get_invite("a").is_none() && store.get_invite("b").is_some());
        assert_eq!(store.channel_invites(Id(1)).unwrap().len(), 1);
        store.handle_invite_create(&Invite { expires_at: Field::Is(When::from_ms(5.0)), ..invite("c", 1) });
        assert!(store.get_invite("c").is_none());
        store.handle_channel_delete(Id(1));
        assert!(store.channel_invites(Id(1)).is_none());
    }
}
