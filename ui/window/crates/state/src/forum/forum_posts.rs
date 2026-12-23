// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/state/ForumPosts.ts

use crate::app::endpoints;
use crate::channel::channel::Channel;
use crate::forum::forum_channel_utils::{get_default_layout, get_default_sort_order, get_default_tag_setting};
use crate::threads::channel_threads::members_by_thread;
use crate::threads::thread_commands::SearchNotReadyBody;
use crate::{channel_threads, channels, permission, thread_guilds};
use base::constants::api_error_codes::api_error_codes;
use base::constants::thread_constants::{forum_sort_order_types, POST_DATA_MAX_IDS, THREAD_SEARCH_MAX_LIMIT};
use base::text::encode_uri_component;
use base::time::{MINUTE, SECOND};
use base::wire::{self, Field, ReactionEmoji};
use base::{Id, Permissions, Str};
use host::http::{self, Error};
use host::log::Logger;
use host::timers::Timer;
use indexmap::IndexSet;
use rx::{untracked, Obs, ObsMap};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("ForumPosts");

const FORUM_SEARCH_DEBOUNCE_MS: i32 = 300;
const POST_DATA_DEBOUNCE_MS: i32 = 50;
const SEARCH_RETRY_MAX_ATTEMPTS: i32 = 6;
const SEARCH_RETRY_MAX_DELAY_MS: f64 = MINUTE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ForumListKind {
    Archived,
    Search,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForumListState {
    pub ids: Rc<[Id]>,
    pub has_more: bool,
    pub loading: bool,
    pub loaded: bool,
    /// The server is still making its index; the search is asked again by itself.
    pub indexing: bool,
    pub failed: bool,
}
impl Default for ForumListState {
    fn default() -> Self {
        Self { ids: Rc::default(), has_more: true, loading: false, loaded: false, indexing: false, failed: false }
    }
}

#[derive(Default, Deserialize)]
struct ThreadSearchResponseBody {
    #[serde(default)]
    threads: Vec<wire::Channel>,
    #[serde(default)]
    members: Vec<wire::ThreadMember>,
    #[serde(default)]
    has_more: bool,
    #[serde(default)]
    first_messages: Vec<wire::Message>,
}

#[derive(Default, Deserialize)]
struct PostData {
    #[serde(default)]
    first_message: Option<wire::Message>,
}

#[derive(Default, Deserialize)]
struct PostDataResponseBody {
    #[serde(default)]
    threads: BTreeMap<Id, Option<PostData>>,
}

fn same_emoji(a: &ReactionEmoji, b: &ReactionEmoji) -> bool {
    match (a.id.value(), b.id.value()) {
        (Some(a), b) => Some(a) == b,
        (None, None) => a.name == b.name,
        (None, Some(_)) => false,
    }
}

/// `None`: nothing changes.
fn apply_reaction(reactions: &[wire::Reaction], emoji: &ReactionEmoji, add: bool, me: bool) -> Option<Vec<wire::Reaction>> {
    let mine = |mine: bool| if mine { Field::Is(true) } else { Field::Absent };
    let mut next = reactions.to_vec();
    let at = next.iter().position(|reaction| same_emoji(&reaction.emoji, emoji));
    let Some((at, existing)) = at.and_then(|at| Some((at, next.get_mut(at)?))) else {
        if !add {
            return None;
        }
        let emoji = ReactionEmoji { id: emoji.id.cloned().into(), name: emoji.name.clone(), ..Default::default() };
        next.push(wire::Reaction { emoji, count: 1, me: mine(me), ..Default::default() });
        return Some(next);
    };
    let had_mine = existing.me.or(false);
    if me && had_mine == add {
        return None;
    }
    if add {
        existing.count += 1;
        existing.me = mine(me || had_mine);
    } else if existing.count <= 1 {
        next.remove(at);
    } else {
        existing.count -= 1;
        if me {
            existing.me = Field::Absent;
        }
    }
    Some(next)
}

type ListKey = (Id, ForumListKind);

pub fn can_request_forum_posts(forum: &Channel) -> bool {
    forum.is_thread_only()
        && thread_guilds().is_active(forum.guild_id)
        && permission().can(Permissions::READ_MESSAGE_HISTORY, forum)
}

pub fn search_retry_delay_ms(retry_after_seconds: Option<f64>, attempt: i32) -> f64 {
    let base = retry_after_seconds.unwrap_or(1.0).max(1.0) * SECOND;
    (base * 2_f64.powi(attempt)).min(SEARCH_RETRY_MAX_DELAY_MS)
}

fn is_search_disabled_error(error: &Error) -> bool {
    error.status == 403 && error.has_code(api_error_codes::FEATURE_TEMPORARILY_DISABLED)
}

struct Search<'a> {
    name: Option<&'a str>,
    tag_ids: &'a [Id],
    tag_setting: &'static str,
    archived: Option<bool>,
    sort_by: &'static str,
    offset: usize,
}

fn build_search_path(forum_id: Id, search: Search) -> String {
    let mut query: Vec<String> = Vec::new();
    query.extend(search.name.map(|name| format!("name={}", encode_uri_component(name))));
    query.extend(search.tag_ids.iter().map(|id| format!("tag={id}")));
    if search.tag_ids.len() > 1 {
        query.push(format!("tag_setting={}", search.tag_setting));
    }
    query.extend(search.archived.map(|archived| format!("archived={archived}")));
    query.push(format!("sort_by={}&sort_order=desc&limit={THREAD_SEARCH_MAX_LIMIT}&offset={}", search.sort_by, search.offset));
    format!("{}?{}", endpoints::channel_threads_search(forum_id), query.join("&"))
}

/// `[...old, ...new]` without the ones that are there already.
fn appended(old: &[Id], new: Vec<Id>) -> Rc<[Id]> {
    old.iter().copied().chain(new.into_iter().filter(|id| !old.contains(id))).collect()
}

type FirstMessage = Option<Rc<wire::Message>>;

/// The posts of forums beyond those the server tells by itself: archived ones, searches, and their first messages.
#[derive(Default)]
pub struct ForumPostsStore {
    lists: ObsMap<ListKey, ForumListState>,
    queries: ObsMap<Id, Str>,
    tag_filters: ObsMap<Id, Rc<[Id]>>,
    sort_overrides: ObsMap<Id, u32>,
    layout_overrides: ObsMap<Id, u32>,
    /// By post; an inner `None` is a message that was deleted.
    first_messages: ObsMap<Id, FirstMessage>,
    /// An answer to an older question is not looked at.
    generations: RefCell<HashMap<ListKey, u32>>,
    retry_timers: RefCell<HashMap<ListKey, Timer>>,
    retry_attempts: RefCell<HashMap<ListKey, i32>>,
    search_timers: RefCell<HashMap<Id, Timer>>,
    requested_post_data: RefCell<HashSet<Id>>,
    pending_post_data: RefCell<BTreeMap<Id, IndexSet<Id>>>,
    post_data_timer: RefCell<Option<Timer>>,
    search_unavailable: Obs<bool>,
}

impl ForumPostsStore {
    pub fn search_unavailable(&self) -> bool {
        self.search_unavailable.get()
    }
    pub fn get_list(&self, forum_id: Id, kind: ForumListKind) -> ForumListState {
        self.lists.get(&(forum_id, kind)).unwrap_or_default()
    }
    pub fn get_query(&self, forum_id: Id) -> Str {
        self.queries.get(&forum_id).unwrap_or_default()
    }
    pub fn is_searching(&self, forum_id: Id) -> bool {
        !self.get_query(forum_id).trim().is_empty()
    }
    pub fn get_tag_filter(&self, forum_id: Id) -> Rc<[Id]> {
        self.tag_filters.get(&forum_id).unwrap_or_default()
    }
    pub fn get_sort_order(&self, forum: &Channel) -> u32 {
        self.sort_overrides.get(&forum.id).unwrap_or_else(|| get_default_sort_order(forum))
    }
    pub fn get_layout(&self, forum: &Channel) -> u32 {
        self.layout_overrides.get(&forum.id).unwrap_or_else(|| get_default_layout(forum))
    }
    /// `None`: not known yet; `Some(None)`: there is none any more.
    pub fn get_first_message(&self, thread_id: Id) -> Option<FirstMessage> {
        self.first_messages.get(&thread_id)
    }

    pub fn set_layout(&self, forum: &Channel, layout: u32) {
        self.layout_overrides.insert(forum.id, layout);
    }

    pub fn set_sort_order(&self, forum: &Channel, sort_order: u32) {
        if untracked(|| self.get_sort_order(forum)) == sort_order {
            return;
        }
        rx::batch(|| {
            self.sort_overrides.insert(forum.id, sort_order);
            self.reset_list(forum.id, ForumListKind::Archived);
        });
    }

    pub fn set_tag_filter(&'static self, forum: &Rc<Channel>, tag_ids: &[Id]) {
        rx::batch(|| {
            self.tag_filters.insert(forum.id, tag_ids.into());
            self.reset_list(forum.id, ForumListKind::Archived);
            if untracked(|| self.is_searching(forum.id)) {
                self.cancel_search_timer(forum.id);
                self.load(forum, ForumListKind::Search, false);
            }
        });
    }

    pub fn toggle_tag(&'static self, forum: &Rc<Channel>, tag_id: Id) {
        let mut tags = untracked(|| self.get_tag_filter(forum.id)).to_vec();
        if tags.contains(&tag_id) {
            tags.retain(|id| *id != tag_id);
        } else {
            tags.push(tag_id);
        }
        self.set_tag_filter(forum, &tags);
    }

    pub fn set_query(&'static self, forum: &Channel, query: impl Into<Str>) {
        let (forum_id, query) = (forum.id, query.into());
        let empty = query.trim().is_empty();
        self.queries.insert(forum_id, query);
        self.cancel_search_timer(forum_id);
        if empty {
            self.reset_list(forum_id, ForumListKind::Search);
            return;
        }
        let timer = Timer::after(FORUM_SEARCH_DEBOUNCE_MS, move || {
            self.cancel_search_timer(forum_id);
            if let Some(forum) = channels().get_channel(forum_id) {
                self.load(&forum, ForumListKind::Search, false);
            }
        });
        self.search_timers.borrow_mut().insert(forum_id, timer);
    }

    fn load(&'static self, forum: &Rc<Channel>, kind: ForumListKind, append: bool) {
        view::spawn(self.fetch_list(forum.clone(), kind, append));
    }

    pub fn load_more(&'static self, forum: &Rc<Channel>, kind: ForumListKind) {
        let loaded = untracked(|| self.get_list(forum.id, kind)).loaded;
        self.load(forum, kind, loaded);
    }

    pub fn retry(&'static self, forum: &Rc<Channel>, kind: ForumListKind) {
        self.retry_attempts.borrow_mut().remove(&(forum.id, kind));
        let list = untracked(|| self.get_list(forum.id, kind));
        self.load(forum, kind, list.loaded && !list.ids.is_empty());
    }

    pub fn request_post_data(&'static self, forum: &Channel, thread_ids: &[Id]) {
        if !untracked(|| can_request_forum_posts(forum)) {
            return;
        }
        let unknown = |id: &Id| !untracked(|| self.first_messages.contains(id)) && self.requested_post_data.borrow_mut().insert(*id);
        let asked: Vec<Id> = thread_ids.iter().copied().filter(unknown).collect();
        let mut pending = self.pending_post_data.borrow_mut();
        if !asked.is_empty() {
            pending.entry(forum.id).or_default().extend(asked);
        }
        if pending.contains_key(&forum.id) && self.post_data_timer.borrow().is_none() {
            let timer = Timer::after(POST_DATA_DEBOUNCE_MS, || self.flush_post_data());
            *self.post_data_timer.borrow_mut() = Some(timer);
        }
    }

    pub fn set_first_message(&self, message: &wire::Message) {
        self.first_messages.insert_always(message.channel_id, Some(Rc::new(message.clone())));
    }

    fn known_first_message(&self, channel_id: Id, message_id: Id) -> Option<Rc<wire::Message>> {
        untracked(|| self.first_messages.get(&message_id)).flatten().filter(|_| message_id == channel_id)
    }

    /// What the update does not tell stays.
    pub fn handle_message_update(&self, message: &wire::Message) {
        let Some(existing) = self.known_first_message(message.channel_id, message.id) else { return };
        let merged = || {
            let mut all = serde_json::to_value(&*existing).ok()?;
            let serde_json::Value::Object(news) = serde_json::to_value(message).ok()? else { return None };
            all.as_object_mut()?.extend(news);
            serde_json::from_value::<wire::Message>(all).ok()
        };
        if let Some(merged) = merged() {
            self.first_messages.insert_always(message.id, Some(Rc::new(merged)));
        }
    }

    pub fn handle_message_delete(&self, channel_id: Id, message_id: Id) {
        if message_id == channel_id && untracked(|| self.first_messages.contains(&message_id)) {
            self.first_messages.insert_always(message_id, None);
        }
    }

    fn set_reactions(&self, existing: &wire::Message, reactions: Vec<wire::Reaction>) {
        let message = wire::Message { reactions: Field::Is(reactions), ..existing.clone() };
        self.first_messages.insert_always(message.id, Some(Rc::new(message)));
    }

    pub fn handle_reaction(&self, channel_id: Id, message_id: Id, emoji: &ReactionEmoji, add: bool, me: bool) {
        let Some(existing) = self.known_first_message(channel_id, message_id) else { return };
        let reactions = existing.reactions.value().map(Vec::as_slice).unwrap_or_default();
        if let Some(reactions) = apply_reaction(reactions, emoji, add, me) {
            self.set_reactions(&existing, reactions);
        }
    }

    pub fn handle_reaction_clear(&self, channel_id: Id, message_id: Id, emoji: Option<&ReactionEmoji>) {
        let Some(existing) = self.known_first_message(channel_id, message_id) else { return };
        let mut reactions = existing.reactions.cloned().unwrap_or_default();
        if reactions.is_empty() {
            return;
        }
        reactions.retain(|reaction| emoji.is_some_and(|emoji| !same_emoji(&reaction.emoji, emoji)));
        self.set_reactions(&existing, reactions);
    }

    pub fn handle_gateway_ready(&self) {
        let entries = |of: &ObsMap<Id, u32>| -> Vec<(Id, u32)> {
            untracked(|| of.with_all(|all| all.iter().map(|(id, value)| (*id, *value)).collect()))
        };
        let (sort, layout) = (entries(&self.sort_overrides), entries(&self.layout_overrides));
        rx::batch(|| {
            self.reset();
            self.sort_overrides.replace(sort);
            self.layout_overrides.replace(layout);
        });
    }

    pub fn purge_forum(&self, forum_id: Id, thread_ids: &[Id]) {
        rx::batch(|| {
            let mut post_ids: HashSet<Id> = thread_ids.iter().copied().collect();
            post_ids.extend(self.pending_post_data.borrow_mut().remove(&forum_id).unwrap_or_default());
            for kind in [ForumListKind::Archived, ForumListKind::Search] {
                post_ids.extend(untracked(|| self.get_list(forum_id, kind)).ids.iter());
                self.reset_list(forum_id, kind);
            }
            self.cancel_search_timer(forum_id);
            self.queries.remove(&forum_id);
            self.tag_filters.remove(&forum_id);
            for id in post_ids {
                self.requested_post_data.borrow_mut().remove(&id);
                self.first_messages.remove(&id);
            }
        });
    }

    pub fn reset(&self) {
        drop((self.retry_timers.take(), self.search_timers.take(), self.post_data_timer.take()));
        self.retry_attempts.borrow_mut().clear();
        self.generations.borrow_mut().clear();
        self.requested_post_data.borrow_mut().clear();
        self.pending_post_data.borrow_mut().clear();
        rx::batch(|| {
            self.lists.clear();
            self.queries.clear();
            self.tag_filters.clear();
            self.sort_overrides.clear();
            self.layout_overrides.clear();
            self.first_messages.clear();
            self.search_unavailable.set(false);
        });
    }

    fn cancel_search_timer(&self, forum_id: Id) {
        let timer = self.search_timers.borrow_mut().remove(&forum_id);
        drop(timer);
    }

    fn cancel_retry(&self, key: ListKey) {
        let timer = self.retry_timers.borrow_mut().remove(&key);
        drop(timer);
    }

    fn next_generation(&self, key: ListKey) -> u32 {
        let mut generations = self.generations.borrow_mut();
        let generation = generations.entry(key).or_default();
        *generation += 1;
        *generation
    }
    fn is_current(&self, key: ListKey, generation: u32) -> bool {
        self.generations.borrow().get(&key) == Some(&generation)
    }

    fn reset_list(&self, forum_id: Id, kind: ForumListKind) {
        let key = (forum_id, kind);
        self.next_generation(key);
        self.cancel_retry(key);
        self.retry_attempts.borrow_mut().remove(&key);
        self.lists.remove(&key);
    }

    async fn fetch_list(&'static self, forum: Rc<Channel>, kind: ForumListKind, append: bool) {
        let key = (forum.id, kind);
        let (may, current, query) =
            untracked(|| (can_request_forum_posts(&forum), self.get_list(forum.id, kind), self.get_query(forum.id)));
        let query = query.trim();
        if !may || (append && (current.loading || !current.has_more)) || (kind == ForumListKind::Search && query.is_empty()) {
            return;
        }
        let generation = self.next_generation(key);
        self.cancel_retry(key);
        let base = if append { current } else { ForumListState::default() };
        self.lists.insert(key, ForumListState { loading: true, failed: false, ..base.clone() });
        if kind == ForumListKind::Archived && self.search_unavailable.get_untracked() {
            self.fetch_archived_fallback(&forum, append, base, generation).await;
            return;
        }
        let (sort_order, tags) = untracked(|| (self.get_sort_order(&forum), self.get_tag_filter(forum.id)));
        let is_search = kind == ForumListKind::Search;
        let path = build_search_path(
            forum.id,
            Search {
                name: is_search.then_some(query),
                tag_ids: &tags,
                tag_setting: get_default_tag_setting(&forum),
                archived: (!is_search).then_some(true),
                sort_by: match sort_order {
                    _ if is_search => "relevance",
                    forum_sort_order_types::CREATION_TIME => "creation_time",
                    _ => "last_message_time",
                },
                offset: base.ids.len(),
            },
        );
        let answer = http::get(path).reply().await;
        if !self.is_current(key, generation) {
            return;
        }
        let failed = match answer {
            Ok(reply) if reply.status == 202 => {
                let body: Option<SearchNotReadyBody> = serde_json::from_str(&reply.text).unwrap_or_default();
                self.schedule_retry(key, append, base, body.and_then(|body| body.retry_after));
                return;
            }
            Ok(reply) => match serde_json::from_str::<ThreadSearchResponseBody>(&reply.text) {
                Ok(body) => {
                    self.retry_attempts.borrow_mut().remove(&key);
                    self.show(key, &forum, &base, body);
                    return;
                }
                Err(error) => error.to_string(),
            },
            Err(error) if is_search_disabled_error(&error) => {
                self.disable_search();
                if !is_search {
                    self.fetch_archived_fallback(&forum, append, base, generation).await;
                }
                return;
            }
            Err(error) => format!("{error:?}"),
        };
        LOGGER.warn(format!("Failed to load {kind:?} posts for forum {}: {failed}", forum.id));
        self.show_failed(key, base);
    }

    /// `base` is empty when this is the first page.
    fn show(&self, key: ListKey, forum: &Channel, base: &ForumListState, body: ThreadSearchResponseBody) {
        rx::batch(|| {
            let ids = appended(&base.ids, self.ingest_search(forum, &body));
            let has_more = body.has_more;
            self.lists.insert(key, ForumListState { ids, has_more, loaded: true, ..Default::default() });
        });
    }

    fn show_failed(&self, key: ListKey, base: ForumListState) {
        self.lists.insert(key, ForumListState { loading: false, indexing: false, failed: true, ..base });
    }

    fn disable_search(&self) {
        let timers = self.search_timers.take();
        drop(timers);
        rx::batch(|| {
            self.search_unavailable.set(true);
            for id in untracked(|| self.queries.keys()) {
                self.reset_list(id, ForumListKind::Search);
            }
            self.queries.clear();
        });
    }

    async fn fetch_archived_fallback(&self, forum: &Channel, append: bool, base: ForumListState, generation: u32) {
        let key = (forum.id, ForumListKind::Archived);
        let last = base.ids.last().copied().filter(|_| append);
        let last = last.and_then(|id| untracked(|| channels().get_channel(id)));
        let before = last.and_then(|last| last.thread_metadata().map(|thread| thread.archive_timestamp.iso()));
        let answer = http::get(endpoints::channel_threads_archived_public(forum.id))
            .query("limit", THREAD_SEARCH_MAX_LIMIT)
            .query_if("before", before)
            .send::<Option<ThreadSearchResponseBody>>()
            .await;
        if !self.is_current(key, generation) {
            return;
        }
        match answer {
            Ok(body) => self.show(key, forum, &base, body.unwrap_or_default()),
            Err(error) => {
                LOGGER.warn(format!("Failed to load archived posts for forum {}: {error:?}", forum.id));
                self.show_failed(key, base);
            }
        }
    }

    fn schedule_retry(&'static self, key: ListKey, append: bool, base: ForumListState, retry_after_seconds: Option<f64>) {
        let attempt = self.retry_attempts.borrow().get(&key).copied().unwrap_or(0);
        if attempt >= SEARCH_RETRY_MAX_ATTEMPTS {
            self.retry_attempts.borrow_mut().remove(&key);
            self.show_failed(key, base);
            return;
        }
        self.retry_attempts.borrow_mut().insert(key, attempt + 1);
        self.lists.insert(key, ForumListState { loading: false, indexing: true, failed: false, ..base });
        let generation = self.generations.borrow().get(&key).copied().unwrap_or(0);
        let timer = Timer::after(search_retry_delay_ms(retry_after_seconds, attempt) as i32, move || {
            self.cancel_retry(key);
            if !self.is_current(key, generation) {
                return;
            }
            if let Some(forum) = channels().get_channel(key.0) {
                self.load(&forum, key.1, append);
            }
        });
        self.retry_timers.borrow_mut().insert(key, timer);
    }

    fn ingest_search(&self, forum: &Channel, body: &ThreadSearchResponseBody) -> Vec<Id> {
        let members = members_by_thread(&body.members);
        let mut ids = Vec::new();
        for thread in &body.threads {
            let member = members.get(&thread.id).copied().or(thread.member.value());
            let post = channel_threads().upsert_with(thread, member, forum.guild_id, false);
            ids.extend(post.filter(|post| post.parent_id == Some(forum.id)).map(|post| post.id));
        }
        body.first_messages.iter().for_each(|message| self.set_first_message(message));
        ids
    }

    fn flush_post_data(&'static self) {
        let timer = self.post_data_timer.take();
        drop(timer);
        for (forum_id, pending) in self.pending_post_data.take() {
            let ids: Vec<Id> = pending.into_iter().collect();
            let forum = untracked(|| channels().get_channel(forum_id).filter(|forum| can_request_forum_posts(forum)));
            if forum.is_none() {
                self.requested_post_data.borrow_mut().retain(|id| !ids.contains(id));
                continue;
            }
            for some in ids.chunks(POST_DATA_MAX_IDS as usize) {
                view::spawn(self.fetch_post_data(forum_id, some.to_vec()));
            }
        }
    }

    async fn fetch_post_data(&'static self, forum_id: Id, thread_ids: Vec<Id>) {
        let request = http::post(endpoints::channel_post_data(forum_id)).json(&serde_json::json!({ "thread_ids": thread_ids }));
        match request.send::<Option<PostDataResponseBody>>().await {
            Ok(body) => rx::batch(|| {
                let mut threads = body.unwrap_or_default().threads;
                for id in thread_ids {
                    if self.requested_post_data.borrow().contains(&id) {
                        let message = threads.remove(&id).flatten().and_then(|post| post.first_message);
                        self.first_messages.insert_always(id, message.map(Rc::new));
                    }
                }
            }),
            Err(error) => {
                self.requested_post_data.borrow_mut().retain(|id| !thread_ids.contains(id));
                LOGGER.warn(format!("Failed to load post data for forum {forum_id}: {error:?}"));
            }
        }
    }
}

rx::store!(pub fn forum_posts() -> ForumPostsStore = ForumPostsStore::default(););

#[cfg(test)]
mod tests {
    use super::*;

    fn emoji(name: &'static str) -> ReactionEmoji {
        ReactionEmoji { name: name.into(), ..Default::default() }
    }

    #[test]
    fn counts_reactions_once() {
        let store = forum_posts();
        store.set_first_message(&wire::Message { id: Id(7), channel_id: Id(7), content: Field::Is("a".into()), ..Default::default() });
        let first = || store.get_first_message(Id(7)).flatten().unwrap();
        let counts = || first().reactions.value().unwrap().iter().map(|one| (one.count, one.me.or(false))).collect::<Vec<_>>();
        store.handle_reaction(Id(7), Id(7), &emoji("x"), true, false);
        store.handle_reaction(Id(7), Id(7), &emoji("x"), true, true);
        store.handle_reaction(Id(7), Id(7), &emoji("x"), true, true);
        store.handle_reaction(Id(7), Id(7), &emoji("y"), true, false);
        assert_eq!(counts(), [(2, true), (1, false)]);
        store.handle_reaction(Id(7), Id(7), &emoji("x"), false, true);
        store.handle_reaction(Id(7), Id(7), &emoji("x"), false, true);
        store.handle_reaction(Id(7), Id(7), &emoji("y"), false, false);
        assert_eq!(counts(), [(1, false)]);
        let update = wire::Message { id: Id(7), channel_id: Id(7), pinned: Field::Is(true), ..Default::default() };
        store.handle_message_update(&update);
        assert_eq!((first().content.cloned(), first().pinned.cloned(), counts().len()), (Some("a".into()), Some(true), 1));
        store.handle_reaction_clear(Id(7), Id(7), None);
        assert!(counts().is_empty());
        store.handle_message_delete(Id(7), Id(7));
        assert_eq!(store.get_first_message(Id(7)), Some(None));
    }

    #[test]
    fn waits_longer_each_time() {
        assert_eq!([0, 1, 5].map(|attempt| search_retry_delay_ms(Some(0.2), attempt)), [1000.0, 2000.0, 32000.0]);
        assert_eq!(search_retry_delay_ms(Some(5.0), 5), 60000.0);
        let search = Search {
            name: Some("a b"),
            tag_ids: &[Id(1), Id(2)],
            tag_setting: "match_all",
            archived: None,
            sort_by: "relevance",
            offset: 25,
        };
        let expected = "/channels/9/threads/search?name=a%20b&tag=1&tag=2&tag_setting=match_all&sort_by=relevance&sort_order=desc&limit=25&offset=25";
        assert_eq!(build_search_path(Id(9), search), expected);
    }
}
