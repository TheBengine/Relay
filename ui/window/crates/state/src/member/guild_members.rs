// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/GuildMembers.ts

pub(crate) mod later;

use crate::member::guild_member::GuildMember;
use crate::{selected_guild, users};
use base::wire::{self, GuildReady};
use base::{Id, Str};
use host::gateway::connection::{connection, MembersRequest};
use host::gateway::event;
use host::log::Logger;
use later::{after, promise, spawn, Promise, Resolver};
use rustc_hash::{FxHashMap, FxHashSet};
use rx::{ObsMap, ObsSet};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::Timer;

/// `FLUXERBOT_ID`
const FLUXERBOT_ID: Id = Id(0);
const MEMBER_REQUEST_TIMEOUT: i32 = 30000;
const MEMBER_NONCE_LENGTH: usize = 32;
const MEMBER_NONCE_CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const MAX_USER_IDS_PER_REQUEST: usize = 100;
static LOGGER: Logger = Logger::new("GuildMembers");

type Members = ObsMap<Id, Rc<GuildMember>>;
type Fetched = Result<Vec<Rc<GuildMember>>, Str>;

struct PendingMemberRequest {
    guild_id: Id,
    resolve: Resolver<Fetched>,
    members: Vec<Rc<GuildMember>>,
    received_chunks: u32,
    requested_user_ids: Vec<Id>,
    mark_missing_as_non_members: bool,
    _timeout: Option<Timer>,
}

/// What `request_pending_members` has asked for and still waits for.
struct Hydration {
    guild_id: Id,
    user_ids: Vec<Id>,
    generation: u32,
    answers: Vec<Promise<Fetched>>,
}

#[derive(Default)]
pub struct GuildMembersStore {
    members: ObsMap<Id, Rc<Members>>,
    non_members: ObsMap<Id, Rc<ObsSet<Id>>>,
    pending_requests: RefCell<FxHashMap<Str, PendingMemberRequest>>,
    loaded_guilds: ObsSet<Id>,
    /// In the order in which they were asked for.
    pending_member_hydration: RefCell<FxHashMap<Id, Vec<Id>>>,
    restored_members: RefCell<FxHashMap<Id, FxHashSet<Id>>>,
    in_flight_member_requests: RefCell<FxHashMap<Id, FxHashSet<Id>>>,
    member_request_generation: Cell<u32>,
}

rx::store!(pub fn guild_members() -> GuildMembersStore = GuildMembersStore::default(););

fn generate_member_nonce() -> Str {
    let mut nonce = String::with_capacity(MEMBER_NONCE_LENGTH);
    for _ in 0..MEMBER_NONCE_LENGTH {
        let at = (js_sys::Math::random() * MEMBER_NONCE_CHARS.len() as f64) as usize;
        nonce.push(char::from(MEMBER_NONCE_CHARS.get(at).copied().unwrap_or(b'a')));
    }
    nonce.into()
}

fn user_id(member: &wire::Member) -> Option<Id> {
    member.user.value().map(|user| user.id)
}

fn unique(ids: &[Id]) -> Vec<Id> {
    let mut seen = FxHashSet::default();
    ids.iter().copied().filter(|id| seen.insert(*id)).collect()
}

fn cache_guild_member_users<'a>(members: impl IntoIterator<Item = &'a wire::Member>) {
    users().cache_users(members.into_iter().filter_map(|member| member.user.value()));
}

/// Whether the store's record says what the server says, about the same record of the person.
fn is_current(existing: &GuildMember, member: &wire::Member) -> bool {
    users().get_user(existing.user.id).is_some_and(|user| Rc::ptr_eq(&user, &existing.user)) && existing.matches(member)
}

fn add_missing(guild_id: Id, members: &Members, incoming: &[&wire::Member]) {
    cache_guild_member_users(incoming.iter().copied());
    for member in incoming {
        let Some(id) = user_id(member) else { continue };
        if !members.get(&id).is_some_and(|existing| is_current(&existing, member)) {
            members.insert_always(id, Rc::new(GuildMember::with_user_cached(guild_id, member, false)));
        }
    }
}

fn get_missing_voice_state_member_user_ids(guild: &GuildReady, members: &Members) -> Vec<Id> {
    let states = guild.voice_states.value().map_or(&[][..], |states| states);
    let missing: Vec<Id> =
        states.iter().filter(|state| state.member.value().is_none() && !members.contains(&state.user_id)).map(|state| state.user_id).collect();
    unique(&missing)
}

impl GuildMembersStore {
    pub fn get_member(&self, guild_id: Id, user_id: Id) -> Option<Rc<GuildMember>> {
        self.members.get(&guild_id)?.get(&user_id)
    }

    pub fn is_membership_known(&self, guild_id: Id, user_id: Id) -> bool {
        user_id == FLUXERBOT_ID
            || self.members.get(&guild_id).is_some_and(|members| members.contains(&user_id))
            || self.is_non_member(guild_id, user_id)
    }

    fn is_non_member(&self, guild_id: Id, user_id: Id) -> bool {
        self.non_members.get(&guild_id).is_some_and(|known| known.contains(&user_id))
    }

    pub fn is_user_timed_out(&self, guild_id: Option<Id>, user_id: Option<Id>) -> bool {
        self.get_communication_disabled_until(guild_id, user_id).is_some()
    }

    pub fn get_communication_disabled_until(&self, guild_id: Option<Id>, user_id: Option<Id>) -> Option<f64> {
        self.get_member(guild_id?, user_id?)?.communication_disabled_until.filter(|until| *until > base::time::now())
    }

    pub fn get_members(&self, guild_id: Id) -> Vec<Rc<GuildMember>> {
        self.members.get(&guild_id).map(|members| members.values()).unwrap_or_default()
    }

    pub fn get_member_count(&self, guild_id: Id) -> usize {
        self.members.get(&guild_id).map_or(0, |members| members.len())
    }

    fn members_of(&self, guild_id: Id) -> Rc<Members> {
        self.members.get(&guild_id).unwrap_or_else(|| {
            let members = Rc::new(Members::default());
            self.members.insert_always(guild_id, members.clone());
            members
        })
    }

    pub fn handle_gateway_ready(&self, guilds: &[GuildReady], keep_restored_members: bool) {
        rx::batch(|| {
            let available: FxHashSet<Id> =
                guilds.iter().filter(|guild| !guild.unavailable.or(false)).map(|guild| guild.id).collect();
            for guild_id in self.members.keys() {
                if !keep_restored_members || !available.contains(&guild_id) {
                    self.members.remove(&guild_id);
                }
            }
            for guild_id in self.non_members.keys() {
                self.non_members.remove(&guild_id);
            }
            self.restored_members.borrow_mut().clear();
            self.loaded_guilds.clear();
            self.reset_member_requests();
            self.pending_member_hydration.borrow_mut().retain(|guild_id, _| available.contains(guild_id));
            for guild in guilds {
                self.adopt_restored_members(guild);
                self.handle_guild_create(guild, false);
            }
        });
    }

    fn adopt_restored_members(&self, guild: &GuildReady) {
        if guild.unavailable.or(false) {
            return;
        }
        let Some(restored) = self.members.get(&guild.id) else { return };
        let live: FxHashSet<Id> = guild.members.value().map_or(&[][..], |members| members).iter().filter_map(user_id).collect();
        let user_ids: FxHashSet<Id> = restored.keys().into_iter().filter(|id| !live.contains(id)).collect();
        if !user_ids.is_empty() {
            self.restored_members.borrow_mut().insert(guild.id, user_ids);
        }
    }

    fn is_restored_member(&self, guild_id: Id, user_id: Id) -> bool {
        self.restored_members.borrow().get(&guild_id).is_some_and(|restored| restored.contains(&user_id))
    }

    fn forget_restored_member(&self, guild_id: Id, user_id: Id) {
        let mut all = self.restored_members.borrow_mut();
        let Some(restored) = all.get_mut(&guild_id) else { return };
        restored.remove(&user_id);
        if restored.is_empty() {
            all.remove(&guild_id);
        }
    }

    /// `synced`: the server says that this is the whole community (`GUILD_SYNC`).
    pub fn handle_guild_create(&self, guild: &GuildReady, synced: bool) {
        if guild.unavailable.or(false) {
            return;
        }
        rx::batch(|| {
            let members = self.members_of(guild.id);
            self.non_members.remove(&guild.id);
            let incoming: Vec<&wire::Member> = guild.members.value().map_or(&[][..], |members| members).iter().collect();
            add_missing(guild.id, &members, &incoming);
            for id in incoming.iter().filter_map(|member| user_id(member)) {
                self.forget_restored_member(guild.id, id);
            }
            let voice: Vec<&wire::Member> = guild
                .voice_states
                .value()
                .map_or(&[][..], |states| states)
                .iter()
                .filter_map(|state| state.member.value())
                .collect();
            add_missing(guild.id, &members, &voice);
            let missing = get_missing_voice_state_member_user_ids(guild, &members);
            if !missing.is_empty() && connection().connected.get_untracked() {
                let guild_id = guild.id;
                spawn(async move {
                    if let Err(error) = guild_members().ensure_members_loaded(guild_id, &missing).await {
                        LOGGER.warn(format!("Failed to fetch missing voice members of {guild_id} after guild create: {error}"));
                    }
                });
            }
            if synced || connection().has_completed_guild_sync(guild.id) {
                self.loaded_guilds.insert(guild.id);
                self.request_pending_members_in_background(guild.id);
            }
        });
    }

    pub fn handle_guild_delete(&self, guild_id: Id) {
        rx::batch(|| {
            self.members.remove(&guild_id);
            self.non_members.remove(&guild_id);
            self.restored_members.borrow_mut().remove(&guild_id);
            self.pending_member_hydration.borrow_mut().remove(&guild_id);
            self.in_flight_member_requests.borrow_mut().remove(&guild_id);
            self.loaded_guilds.remove(&guild_id);
        });
    }

    pub fn handle_member_add(&self, guild_id: Id, member: &wire::Member) {
        self.put_member(guild_id, member);
    }

    fn put_member(&self, guild_id: Id, member: &wire::Member) -> Option<Rc<GuildMember>> {
        let id = user_id(member)?;
        rx::batch(|| {
            let record = Rc::new(GuildMember::new(guild_id, member));
            self.members_of(guild_id).insert_always(id, record.clone());
            if let Some(known) = self.non_members.get(&guild_id) {
                known.remove(&id);
            }
            self.forget_restored_member(guild_id, id);
            Some(record)
        })
    }

    pub fn hydrate_if_missing(&self, guild_id: Id, member: &wire::Member) {
        let Some(id) = user_id(member) else { return };
        if self.get_member(guild_id, id).is_none() || self.is_restored_member(guild_id, id) {
            self.put_member(guild_id, member);
        }
    }

    pub fn hydrate_or_refresh(&self, guild_id: Id, member: &wire::Member) {
        let Some(user) = member.user.value() else { return };
        let Some(existing) = self.get_member(guild_id, user.id) else {
            self.hydrate_if_missing(guild_id, member);
            return;
        };
        rx::batch(|| {
            users().handle_user_update(user, false);
            self.forget_restored_member(guild_id, user.id);
            if !is_current(&existing, member) {
                self.members_of(guild_id).insert_always(user.id, Rc::new(GuildMember::new(guild_id, member)));
            }
        });
    }

    pub fn handle_member_remove(&self, guild_id: Id, user_id: Id) {
        rx::batch(|| {
            self.mark_as_non_member(guild_id, user_id);
            self.forget_restored_member(guild_id, user_id);
            let Some(members) = self.members.get(&guild_id) else { return };
            members.remove(&user_id);
            if members.is_empty() {
                self.members.remove(&guild_id);
            }
        });
    }

    pub fn handle_guild_role_delete(&self, guild_id: Id, role_id: Id) {
        let Some(members) = self.members.get(&guild_id) else { return };
        rx::batch(|| {
            for member in members.values().into_iter().filter(|member| member.has_role(role_id)) {
                let mut next = (*member).clone();
                next.roles.retain(|role| *role != role_id);
                if let Some(user) = users().get_user(member.user.id) {
                    next.user = user;
                }
                members.insert_always(member.user.id, Rc::new(next));
            }
        });
    }

    pub fn handle_members_chunk(&self, chunk: &event::GuildMembersChunk) {
        let guild_id = chunk.guild_id;
        rx::batch(|| {
            self.members_of(guild_id);
            let new_members: Vec<_> = chunk.members.iter().filter_map(|member| self.put_member(guild_id, member)).collect();
            let Some(nonce) = chunk.nonce.value().filter(|nonce| !nonce.is_empty()) else { return };
            let done = {
                let mut requests = self.pending_requests.borrow_mut();
                let Some(pending) = requests.get_mut(nonce) else { return };
                pending.members.extend(new_members);
                pending.received_chunks += 1;
                if pending.received_chunks < chunk.chunk_count {
                    return;
                }
                requests.remove(nonce)
            };
            if let Some(pending) = done {
                self.mark_not_found_as_non_members(&pending);
                pending.resolve.resolve(Ok(pending.members));
            }
        });
    }

    fn mark_not_found_as_non_members(&self, pending: &PendingMemberRequest) {
        if !pending.mark_missing_as_non_members {
            return;
        }
        let returned: FxHashSet<Id> = pending.members.iter().map(|member| member.user.id).collect();
        for id in pending.requested_user_ids.iter().copied().filter(|id| !returned.contains(id)) {
            if self.is_restored_member(pending.guild_id, id) {
                self.handle_member_remove(pending.guild_id, id);
            } else {
                self.mark_as_non_member(pending.guild_id, id);
            }
        }
    }

    fn mark_as_non_member(&self, guild_id: Id, user_id: Id) {
        let known = self.non_members.get(&guild_id).unwrap_or_else(|| {
            let known = Rc::new(ObsSet::default());
            self.non_members.insert_always(guild_id, known.clone());
            known
        });
        known.insert(user_id);
    }

    /// `presences` is `true` unless told otherwise.
    pub async fn fetch_members(
        &self,
        guild_id: Id,
        query: Option<Str>,
        limit: Option<u32>,
        user_ids: Option<Vec<Id>>,
        presences: Option<bool>,
        mark_missing_as_non_members: bool,
    ) -> Fetched {
        let answers = self.begin_fetch(guild_id, query, limit, user_ids, presences, mark_missing_as_non_members);
        all(answers).await
    }

    fn begin_fetch(
        &self,
        guild_id: Id,
        query: Option<Str>,
        limit: Option<u32>,
        user_ids: Option<Vec<Id>>,
        presences: Option<bool>,
        mark_missing: bool,
    ) -> Vec<Promise<Fetched>> {
        let asked = user_ids.unwrap_or_default();
        let ids: Vec<Id> = asked.iter().copied().filter(|id| *id != FLUXERBOT_ID).collect();
        if !asked.is_empty() && ids.is_empty() {
            return Vec::new();
        }
        if ids.is_empty() {
            return vec![self.send_fetch(guild_id, query, limit, ids, presences, mark_missing)];
        }
        ids.chunks(MAX_USER_IDS_PER_REQUEST)
            .map(|ids| self.send_fetch(guild_id, query.clone(), limit, ids.to_vec(), presences, mark_missing))
            .collect()
    }

    fn send_fetch(
        &self,
        guild_id: Id,
        query: Option<Str>,
        limit: Option<u32>,
        ids: Vec<Id>,
        presences: Option<bool>,
        mark_missing_as_non_members: bool,
    ) -> Promise<Fetched> {
        let (resolve, answer) = promise();
        if !connection().connected.get_untracked() {
            resolve.resolve(Err("Gateway socket is not connected".into()));
            return answer;
        }
        let nonce = generate_member_nonce();
        let timeout = after(MEMBER_REQUEST_TIMEOUT, {
            let nonce = nonce.clone();
            move || {
                let pending = guild_members().pending_requests.borrow_mut().remove(&nonce);
                if let Some(pending) = pending {
                    pending.resolve.resolve(Err("Request timed out".into()));
                }
            }
        });
        self.pending_requests.borrow_mut().insert(
            nonce.clone(),
            PendingMemberRequest {
                guild_id,
                resolve,
                members: Vec::new(),
                received_chunks: 0,
                requested_user_ids: unique(&ids),
                mark_missing_as_non_members,
                _timeout: timeout,
            },
        );
        connection().request_guild_members(MembersRequest {
            guild_id,
            query: query.filter(|query| !query.is_empty()),
            limit,
            user_ids: (!ids.is_empty()).then_some(ids),
            presences: Some(presences.unwrap_or(true)),
            nonce: Some(nonce),
            ..Default::default()
        });
        answer
    }

    pub fn request_members_in_background(&self, guild_ids: &[Id], query: Option<Str>, limit: Option<u32>, presences: Option<bool>) {
        let guild_ids = unique(guild_ids);
        if guild_ids.is_empty() || !connection().connected.get_untracked() {
            return;
        }
        connection().request_guild_members(MembersRequest {
            guild_ids: Some(guild_ids),
            query,
            limit,
            presences,
            ..Default::default()
        });
    }

    pub async fn ensure_members_loaded(&self, guild_id: Id, user_ids: &[Id]) -> Result<(), Str> {
        let missing = self.get_missing_member_ids(guild_id, user_ids);
        if missing.is_empty() {
            return Ok(());
        }
        self.fetch_members(guild_id, None, None, Some(missing), None, true).await.map(|_| ())
    }

    pub async fn hydrate_members(&self, guild_id: Id, user_ids: &[Id]) {
        let missing = self.get_missing_member_ids(guild_id, user_ids);
        if missing.is_empty() {
            return;
        }
        {
            let mut all = self.pending_member_hydration.borrow_mut();
            let pending = all.entry(guild_id).or_default();
            for id in missing {
                if !pending.contains(&id) {
                    pending.push(id);
                }
            }
        }
        if !connection().has_completed_guild_sync(guild_id)
            && rx::untracked(|| selected_guild().selected_guild_id()) == Some(guild_id)
        {
            connection().sync_guild(guild_id);
        }
        if let Some(hydration) = self.request_pending_members(guild_id) {
            self.finish_hydration(hydration).await;
        }
    }

    pub fn handle_connection_resumed(&self) {
        self.reset_member_requests();
        let guild_ids: Vec<Id> = self.pending_member_hydration.borrow().keys().copied().collect();
        for guild_id in guild_ids {
            self.request_pending_members_in_background(guild_id);
        }
    }

    fn reset_member_requests(&self) {
        self.member_request_generation.set(self.member_request_generation.get().wrapping_add(1));
        self.in_flight_member_requests.borrow_mut().clear();
    }

    fn get_missing_member_ids(&self, guild_id: Id, user_ids: &[Id]) -> Vec<Id> {
        let known = self.members.get(&guild_id);
        let mut ids = unique(user_ids);
        ids.retain(|id| {
            *id != FLUXERBOT_ID
                && (!known.as_ref().is_some_and(|known| known.contains(id)) || self.is_restored_member(guild_id, *id))
                && !self.is_non_member(guild_id, *id)
        });
        ids
    }

    fn request_pending_members_in_background(&self, guild_id: Id) {
        if let Some(hydration) = self.request_pending_members(guild_id) {
            spawn(guild_members().finish_hydration(hydration));
        }
    }

    fn request_pending_members(&self, guild_id: Id) -> Option<Hydration> {
        if !connection().has_completed_guild_sync(guild_id) {
            return None;
        }
        let pending = self.pending_member_hydration.borrow().get(&guild_id).cloned()?;
        let still_missing = rx::untracked(|| self.get_missing_member_ids(guild_id, &pending));
        if still_missing.is_empty() {
            self.pending_member_hydration.borrow_mut().remove(&guild_id);
            return None;
        }
        self.pending_member_hydration.borrow_mut().insert(guild_id, still_missing.clone());
        let user_ids: Vec<Id> = {
            let mut all = self.in_flight_member_requests.borrow_mut();
            let in_flight = all.entry(guild_id).or_default();
            still_missing.into_iter().filter(|id| in_flight.insert(*id)).collect()
        };
        if user_ids.is_empty() {
            return None;
        }
        let generation = self.member_request_generation.get();
        let answers = self.begin_fetch(guild_id, None, None, Some(user_ids.clone()), None, true);
        Some(Hydration { guild_id, user_ids, generation, answers })
    }

    async fn finish_hydration(&self, hydration: Hydration) {
        let Hydration { guild_id, user_ids, generation, answers } = hydration;
        let result = all(answers).await;
        let is_same = generation == self.member_request_generation.get();
        match result {
            Ok(_) if is_same => forget(&mut self.pending_member_hydration.borrow_mut(), guild_id, |pending| {
                pending.retain(|id| !user_ids.contains(id));
                pending.is_empty()
            }),
            Ok(_) => {}
            Err(error) => LOGGER.warn(format!(
                "Failed to hydrate {} members of {guild_id}, will retry on the next load or reconnect: {error}",
                user_ids.len()
            )),
        }
        if is_same {
            forget(&mut self.in_flight_member_requests.borrow_mut(), guild_id, |in_flight| {
                in_flight.retain(|id| !user_ids.contains(id));
                in_flight.is_empty()
            });
        }
    }

    pub fn is_guild_fully_loaded(&self, guild_id: Id) -> bool {
        self.loaded_guilds.contains(&guild_id)
    }
}

/// `take` answers whether nothing is left.
fn forget<T>(all: &mut FxHashMap<Id, T>, guild_id: Id, take: impl FnOnce(&mut T) -> bool) {
    if all.get_mut(&guild_id).is_some_and(take) {
        all.remove(&guild_id);
    }
}

async fn all(answers: Vec<Promise<Fetched>>) -> Fetched {
    let mut members = Vec::new();
    for answer in answers {
        members.extend(answer.await?);
    }
    Ok(members)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire::Field;

    fn member(id: u64, roles: &[u64]) -> wire::Member {
        wire::Member {
            user: Field::Is(wire::User { id: Id(id), username: Field::Is(format!("u{id}").into()), ..Default::default() }),
            roles: Field::Is(roles.iter().map(|role| Id(*role)).collect()),
            joined_at: Field::Is(wire::When::from_ms(1.0)),
            ..Default::default()
        }
    }
    fn guild(id: u64, members: Vec<wire::Member>) -> GuildReady {
        GuildReady { id: Id(id), members: Field::Is(members), ..Default::default() }
    }

    #[test]
    fn restored_members_stay_until_the_server_denies_them() {
        let store = guild_members();
        store.handle_gateway_ready(&[guild(1, vec![member(10, &[]), member(11, &[5])])], false);
        store.handle_guild_role_delete(Id(1), Id(5));
        assert!(store.get_member(Id(1), Id(11)).unwrap().roles.is_empty());
        store.handle_gateway_ready(&[guild(1, vec![member(10, &[])])], true);
        assert_eq!(store.get_member_count(Id(1)), 2);
        assert_eq!(store.get_missing_member_ids(Id(1), &[Id(0), Id(10), Id(11), Id(12), Id(11)]), [Id(11), Id(12)]);

        let (resolve, mut answer) = promise();
        store.pending_requests.borrow_mut().insert(
            "n".into(),
            PendingMemberRequest {
                guild_id: Id(1),
                resolve,
                members: Vec::new(),
                received_chunks: 0,
                requested_user_ids: vec![Id(11), Id(12), Id(13)],
                mark_missing_as_non_members: true,
                _timeout: None,
            },
        );
        let chunk = |members, chunk_index| event::GuildMembersChunk {
            guild_id: Id(1),
            members,
            chunk_index,
            chunk_count: 2,
            not_found: Vec::new(),
            presences: Vec::new(),
            nonce: Field::Is("n".into()),
        };
        store.handle_members_chunk(&chunk(vec![member(13, &[])], 0));
        assert!(!store.is_membership_known(Id(1), Id(12)), "one chunk is still missing");
        store.handle_members_chunk(&chunk(vec![], 1));
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        let std::task::Poll::Ready(Ok(found)) = std::future::Future::poll(std::pin::Pin::new(&mut answer), &mut context) else { panic!() };
        assert_eq!(found.len(), 1);
        assert!(store.get_member(Id(1), Id(11)).is_none() && store.is_membership_known(Id(1), Id(11)));
        assert!(store.is_membership_known(Id(1), Id(12)) && store.get_missing_member_ids(Id(1), &[Id(12)]).is_empty());

        store.handle_member_remove(Id(1), Id(10));
        store.handle_member_remove(Id(1), Id(13));
        assert_eq!(store.get_member_count(Id(1)), 0);
        store.handle_member_add(Id(1), &member(10, &[]));
        assert!(store.get_member(Id(1), Id(10)).is_some());
    }
}
