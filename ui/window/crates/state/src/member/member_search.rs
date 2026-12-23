// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/state/MemberSearch.ts

pub use crate::member::member_search_worker::{MemberSearchFilters, MemberSearchResult};

use crate::member::guild_member::GuildMember;
use crate::member::guild_members::later::soon;
use crate::member::member_search_worker::{MemberSearchWorker, SearchQuery, TransformedMember};
use crate::user::user::User;
use crate::{guild_members, guilds, relationships, users};
use base::constants::user_constants::relationship_types;
use base::{Id, Str};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub type QueryBlacklist = FxHashSet<Id>;
pub type QueryWhitelist = FxHashSet<Id>;
/// How much more a person counts.
pub type QueryBoosters = FxHashMap<Id, f64>;

pub const DEFAULT_LIMIT: usize = 10;
const MEMBER_FETCH_DEDUPE_MS: f64 = 60_000.0;
const MEMBER_FETCH_SETTLE_MS: f64 = 750.0;
const MEMBER_FETCH_LIMIT: u32 = 25;

fn is_friend_relationship(user_id: Id) -> bool {
    relationships().get_relationship(user_id).is_some_and(|relationship| relationship.kind == relationship_types::FRIEND)
}

fn get_transformed_user(user: &User) -> TransformedMember {
    TransformedMember {
        id: user.id,
        username: user.tag(),
        global_name: Some(user.global_name.clone()),
        is_bot: Some(user.bot),
        is_friend: Some(is_friend_relationship(user.id)),
        guild: None,
        remove_guild: None,
    }
}

fn get_transformed_member(member: &GuildMember, guild_id: Id) -> TransformedMember {
    TransformedMember { guild: Some((guild_id, member.nick.clone())), ..get_transformed_user(&member.user) }
}

fn get_member_removal(member_id: Id, guild_id: Id) -> TransformedMember {
    TransformedMember { id: member_id, remove_guild: Some(guild_id), ..Default::default() }
}

#[derive(Default)]
enum InFlight {
    #[default]
    None,
    /// `false` in the source: answers are dropped until the next search.
    Cancelled,
    Query(SearchQuery),
}

struct Context {
    id: u32,
    deliver_results: Box<dyn Fn(Vec<MemberSearchResult>)>,
    max_results: usize,
    in_flight: RefCell<InFlight>,
    queued: RefCell<Option<SearchQuery>>,
    latest_generation: Cell<u32>,
    worker: RefCell<Option<Rc<MemberSearchWorker>>>,
}

/// A search field. Call `destroy` when it goes away.
#[derive(Clone)]
pub struct SearchContext(Rc<Context>);

impl SearchContext {
    pub fn destroy(&self) {
        self.cancel_search();
        member_search().contexts.borrow_mut().retain(|context| context.0.id != self.0.id);
        self.attach_to_worker(None);
    }

    fn attach_to_worker(&self, next: Option<Rc<MemberSearchWorker>>) {
        let previous = self.0.worker.replace(next.clone());
        let is_same = match (&previous, &next) {
            (Some(previous), Some(next)) => Rc::ptr_eq(previous, next),
            (previous, next) => previous.is_none() && next.is_none(),
        };
        if is_same || next.is_none() {
            return;
        }
        let query = match &*self.0.in_flight.borrow() {
            InFlight::Cancelled => return,
            InFlight::Query(query) => Some(query.clone()),
            InFlight::None => None,
        };
        match query {
            Some(query) => self.send(query),
            None => self.flush_queued_query(),
        }
    }

    fn send(&self, query: SearchQuery) {
        let Some(worker) = self.0.worker.borrow().clone() else { return };
        let context: Weak<Context> = Rc::downgrade(&self.0);
        let from = Rc::downgrade(&worker);
        // An answer of the worker comes as a message, so never while its question is still being asked.
        let post = move |results: Vec<MemberSearchResult>, generation: u32| {
            let (context, from) = (context.clone(), from.clone());
            soon(move || {
                if let Some(context) = context.upgrade() {
                    SearchContext(context).handle_results(&from, results, generation);
                }
            });
        };
        worker.register_query(self.0.id, query, Rc::new(post));
    }

    fn handle_results(&self, from: &Weak<MemberSearchWorker>, results: Vec<MemberSearchResult>, generation: u32) {
        let is_attached = self.0.worker.borrow().as_ref().is_some_and(|worker| Rc::as_ptr(worker) == from.as_ptr());
        if !is_attached {
            return;
        }
        let is_cancelled = matches!(*self.0.in_flight.borrow(), InFlight::Cancelled);
        if generation == self.0.latest_generation.get() && !is_cancelled {
            (self.0.deliver_results)(results);
        }
        let is_answered = matches!(&*self.0.in_flight.borrow(), InFlight::Query(query) if query.generation == generation);
        if is_answered {
            self.0.in_flight.replace(InFlight::None);
            self.flush_queued_query();
        }
    }

    pub fn cancel_search(&self) {
        self.0.in_flight.replace(InFlight::Cancelled);
        self.0.queued.replace(None);
        if let Some(worker) = self.0.worker.borrow().as_ref() {
            worker.unregister_query(self.0.id);
        }
    }

    /// While a search runs only the last one that was asked for waits.
    pub fn begin_search(
        &self,
        query: &str,
        filters: MemberSearchFilters,
        blacklist: QueryBlacklist,
        whitelist: QueryWhitelist,
        boosters: QueryBoosters,
    ) {
        let generation = self.0.latest_generation.get() + 1;
        self.0.latest_generation.set(generation);
        let query = Str::from(query.to_owned());
        let limit = self.0.max_results;
        self.0.queued.replace(Some(SearchQuery { query, limit, filters, blacklist, whitelist, boosters, generation }));
        self.flush_queued_query();
    }

    fn flush_queued_query(&self) {
        if matches!(*self.0.in_flight.borrow(), InFlight::Query(_)) {
            return;
        }
        let Some(query) = self.0.queued.take() else { return };
        self.0.in_flight.replace(InFlight::Query(query.clone()));
        self.send(query);
    }
}

#[derive(Default)]
pub struct MemberSearchStore {
    worker: RefCell<Option<Rc<MemberSearchWorker>>>,
    contexts: RefCell<Vec<SearchContext>>,
    next_context: Cell<u32>,
    recent_fetches: RefCell<FxHashMap<String, f64>>,
}

rx::store!(pub fn member_search() -> MemberSearchStore = MemberSearchStore::default(););

impl MemberSearchStore {
    pub fn initialize(&self) {
        if self.worker.borrow().is_some() {
            return;
        }
        let worker = Rc::new(MemberSearchWorker::default());
        self.worker.replace(Some(worker.clone()));
        rx::untracked(|| self.send_initial_members());
        self.attach_all(Some(worker));
    }

    fn attach_all(&self, worker: Option<Rc<MemberSearchWorker>>) {
        let contexts = self.contexts.borrow().clone();
        for context in contexts {
            context.attach_to_worker(worker.clone());
        }
    }

    fn update_members(&self, members: Vec<TransformedMember>) {
        let worker = self.worker.borrow().clone();
        if let Some(worker) = worker.filter(|_| !members.is_empty()) {
            worker.apply_user_updates(members);
        }
    }

    fn is_idle(&self) -> bool {
        self.worker.borrow().is_none()
    }

    fn members_of(&self, guild_id: Id) -> Vec<TransformedMember> {
        guild_members().get_members(guild_id).iter().map(|member| get_transformed_member(member, guild_id)).collect()
    }

    fn send_initial_members(&self) {
        let mut all: Vec<TransformedMember> = users().users_list().iter().map(|user| get_transformed_user(user)).collect();
        for guild in guilds().get_guilds() {
            all.extend(self.members_of(guild.id));
        }
        self.update_members(all);
    }

    pub fn handle_gateway_ready(&self) {
        self.terminate();
        self.initialize();
    }

    pub fn handle_logout(&self) {
        self.terminate();
    }

    pub fn handle_guild_create(&self, guild_id: Id) {
        if !self.is_idle() {
            self.update_members(self.members_of(guild_id));
        }
    }

    /// Before the members of the community are forgotten.
    pub fn handle_guild_delete(&self, guild_id: Id) {
        if !self.is_idle() {
            let members = guild_members().get_members(guild_id);
            self.update_members(members.iter().map(|member| get_member_removal(member.user.id, guild_id)).collect());
        }
    }

    pub fn handle_member_add(&self, guild_id: Id, member_id: Id) {
        if self.is_idle() {
            return;
        }
        if let Some(member) = guild_members().get_member(guild_id, member_id) {
            self.update_members(vec![get_transformed_member(&member, guild_id)]);
        }
    }

    pub fn handle_member_update(&self, guild_id: Id, member_id: Id) {
        self.handle_member_add(guild_id, member_id);
    }

    pub fn handle_member_remove(&self, guild_id: Id, member_id: Id) {
        if self.is_idle() {
            return;
        }
        let removal = match guild_members().get_member(guild_id, member_id) {
            Some(member) => TransformedMember { remove_guild: Some(guild_id), ..get_transformed_member(&member, guild_id) },
            None => get_member_removal(member_id, guild_id),
        };
        self.update_members(vec![removal]);
    }

    pub fn handle_members_chunk(&self, guild_id: Id, members: &[Rc<GuildMember>]) {
        if !self.is_idle() {
            self.update_members(members.iter().map(|member| get_transformed_member(member, guild_id)).collect());
        }
    }

    pub fn handle_friendship_change(&self, user_id: Id, is_friend: bool) {
        if self.is_idle() {
            return;
        }
        if let Some(user) = users().get_user(user_id) {
            self.update_members(vec![TransformedMember { is_friend: Some(is_friend), ..get_transformed_user(&user) }]);
        }
    }

    /// `callback` gets the people found, the best first, also again when people change. `limit`: usually [`DEFAULT_LIMIT`].
    pub fn get_search_context(&self, callback: impl Fn(Vec<MemberSearchResult>) + 'static, limit: usize) -> SearchContext {
        self.initialize();
        let id = self.next_context.get();
        self.next_context.set(id.wrapping_add(1));
        let context = SearchContext(Rc::new(Context {
            id,
            deliver_results: Box::new(callback),
            max_results: limit,
            in_flight: RefCell::default(),
            queued: RefCell::default(),
            latest_generation: Cell::new(0),
            worker: RefCell::default(),
        }));
        self.contexts.borrow_mut().push(context.clone());
        context.attach_to_worker(self.worker.borrow().clone());
        context
    }

    fn terminate(&self) {
        if self.worker.take().is_some() {
            self.attach_all(None);
        }
    }

    /// Asks the server for people with such a name; its answer reaches the searches through the members.
    pub async fn fetch_members_in_background(&self, query: &str, guild_ids: &[Id], priority_guild_id: Option<Id>) {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut eligible: Vec<Id> =
            rx::untracked(|| guild_ids.iter().copied().filter(|id| guilds().get_guild(*id).is_some()).collect());
        eligible.sort_by_key(|id| priority_guild_id.is_some_and(|first| first != *id));
        if eligible.is_empty() {
            return;
        }
        let ids: Vec<String> = eligible.iter().map(|id| id.to_string()).collect();
        let key = format!("{}:{}", ids.join(","), trimmed.to_lowercase());
        let now = base::time::now();
        {
            let mut recent = self.recent_fetches.borrow_mut();
            recent.retain(|_, requested_at| now - *requested_at < MEMBER_FETCH_DEDUPE_MS);
            if recent.contains_key(&key) {
                return;
            }
            recent.insert(key, now);
        }
        let query = Str::from(trimmed.to_owned());
        guild_members().request_members_in_background(&eligible, Some(query), Some(MEMBER_FETCH_LIMIT), Some(true));
        host::timers::sleep(MEMBER_FETCH_SETTLE_MS).await;
    }
}

pub fn start() {
    crate::app::resettable_states::register("MemberSearch", || member_search().handle_logout());
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::wire;

    #[test]
    fn a_search_answers_again_when_people_change() {
        let member = |id: &str, nick: &str| -> wire::Member {
            serde_json::from_value(serde_json::json!({"user": {"id": id, "username": "user"}, "nick": nick, "roles": []})).unwrap()
        };
        let found: Rc<RefCell<Vec<Vec<Id>>>> = Rc::default();
        let store = member_search();
        let context = store.get_search_context(
            {
                let found = found.clone();
                move |results| found.borrow_mut().push(results.iter().map(|hit| hit.id).collect())
            },
            DEFAULT_LIMIT,
        );
        let search = |query: &str| {
            let filters = MemberSearchFilters { guild: Some(Id(7)), ..Default::default() };
            context.begin_search(query, filters, FxHashSet::default(), FxHashSet::default(), FxHashMap::default());
        };
        search("an");
        guild_members().handle_member_add(Id(7), &member("1", "Anna"));
        store.handle_member_add(Id(7), Id(1));
        let worker = store.worker.borrow().clone().unwrap();
        worker.execute_pending();
        guild_members().handle_member_add(Id(8), &member("2", "Anton"));
        store.handle_member_add(Id(8), Id(2));
        worker.execute_pending();
        assert_eq!(*found.borrow(), [vec![], vec![Id(1)]], "other communities do not matter to it");
        store.handle_member_remove(Id(7), Id(1));
        worker.execute_pending();
        assert_eq!(found.borrow().last().unwrap().len(), 0);
        context.cancel_search();
        store.handle_member_add(Id(7), Id(1));
        worker.execute_pending();
        assert_eq!(found.borrow().len(), 3);
        search("an");
        assert_eq!(found.borrow().last().unwrap()[..], [Id(1)]);
        context.destroy();
        search("an");
        assert_eq!(found.borrow().len(), 4);
    }
}
