// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/member/workers/MemberSearchWorker.ts and MemberSearchProtocol.ts

//! The index of people behind [`member_search`](super::member_search::member_search). The source runs it in
//! a worker; here it runs in place.

use crate::member::guild_members::later::after;
use base::text::utf16_len;
use base::{Id, Str};
use indexmap::IndexMap;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;
use view::Timer;

const SCORE_EXACT_PREFIX: f64 = 10.0;
const SCORE_CONTAINS: f64 = 5.0;
const SCORE_FUZZY: f64 = 1.0;
const MAX_SEARCH_RESULTS: usize = 100;
const DEBOUNCE_MS: i32 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemberSearchFilters {
    pub friends: bool,
    pub guild: Option<Id>,
}

/// A person as the index gets them: `None` leaves what it knows.
#[derive(Clone, Debug, Default)]
pub(super) struct TransformedMember {
    pub id: Id,
    pub username: Str,
    pub global_name: Option<Option<Str>>,
    pub is_bot: Option<bool>,
    pub is_friend: Option<bool>,
    /// The community they are a member of, and their name there.
    pub guild: Option<(Id, Option<Str>)>,
    pub remove_guild: Option<Id>,
}

/// One of the people found.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberSearchResult {
    pub id: Id,
    pub username: Str,
    pub is_bot: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct SearchQuery {
    pub query: Str,
    pub limit: usize,
    pub filters: MemberSearchFilters,
    pub blacklist: FxHashSet<Id>,
    pub whitelist: FxHashSet<Id>,
    pub boosters: FxHashMap<Id, f64>,
    pub generation: u32,
}

struct SearchForm {
    value: Str,
    lower: String,
    /// Without accents, where there are any.
    stripped: Option<String>,
}

#[derive(Default)]
struct IndexedUser {
    username: Str,
    global_name: Option<Str>,
    is_bot: bool,
    is_friend: bool,
    guilds: FxHashSet<Id>,
    named: Vec<SearchForm>,
    per_guild: IndexMap<Id, SearchForm, FxBuildHasher>,
}

struct SearchResult<'a> {
    id: Id,
    user: &'a IndexedUser,
    rank_label: &'a str,
    score: f64,
}

#[cfg(target_arch = "wasm32")]
fn normalize<'a>(text: &'a str, form: &str) -> Cow<'a, str> {
    Cow::Owned(js_sys::JsString::from(text).normalize(form).into())
}
#[cfg(not(target_arch = "wasm32"))]
fn normalize<'a>(text: &'a str, _form: &str) -> Cow<'a, str> {
    Cow::Borrowed(text)
}

/// `stripCombiningMarks`; `None` when there are none.
fn strip_combining_marks(text: &str) -> Option<String> {
    if text.is_ascii() {
        return None;
    }
    let is_mark = |c: char| ('\u{300}'..='\u{36f}').contains(&c);
    let decomposed = normalize(text, "NFD");
    if !decomposed.contains(is_mark) {
        return None;
    }
    let without: String = decomposed.chars().filter(|c| !is_mark(*c)).collect();
    Some(normalize(&without, "NFC").into_owned())
}

impl SearchForm {
    /// `toSearchForm`
    fn new(value: Str) -> Self {
        let lower = value.to_lowercase();
        let stripped = strip_combining_marks(&lower);
        Self { value, lower, stripped }
    }

    /// `scoreSearchForm`
    fn score(&self, lowered_query: &str, stripped_query: Option<&str>) -> f64 {
        let stripped = (self.stripped.is_some() || stripped_query.is_some())
            .then(|| (self.stripped.as_deref().unwrap_or(&self.lower), stripped_query.unwrap_or(lowered_query)));
        let any = |test: fn(&str, &str) -> bool| {
            test(&self.lower, lowered_query) || stripped.is_some_and(|(name, query)| test(name, query))
        };
        if any(|name, query| name.starts_with(query)) {
            SCORE_EXACT_PREFIX
        } else if any(|name, query| name.contains(query)) {
            SCORE_CONTAINS
        } else if any(|name, query| fuzzy_match(query, name)) {
            SCORE_FUZZY
        } else {
            0.0
        }
    }
}

/// All letters of the needle in their order, with others between them.
fn fuzzy_match(needle: &str, haystack: &str) -> bool {
    match utf16_len(needle).cmp(&utf16_len(haystack)) {
        Ordering::Greater => return false,
        Ordering::Equal => return needle == haystack,
        Ordering::Less => {}
    }
    let mut haystack = haystack.encode_utf16();
    needle.encode_utf16().all(|unit| haystack.any(|other| other == unit))
}

/// The best first: `Less` when `a` stands before `b`.
fn sort_by_match_score(a: &SearchResult, b: &SearchResult) -> Ordering {
    b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal).then_with(|| {
        let (a, b) = (a.rank_label.to_lowercase(), b.rank_label.to_lowercase());
        a.encode_utf16().cmp(b.encode_utf16())
    })
}

fn insert_search_result<'a>(shortlist: &mut Vec<SearchResult<'a>>, candidate: SearchResult<'a>, limit: usize) {
    let at = shortlist.iter().position(|other| sort_by_match_score(&candidate, other) == Ordering::Less);
    if at.is_none() && shortlist.len() >= limit {
        return;
    }
    shortlist.insert(at.unwrap_or(shortlist.len()), candidate);
    shortlist.truncate(limit);
}

impl IndexedUser {
    /// `getFallbackLabel`
    fn fallback_label(&self, guild: Option<Id>) -> &str {
        let nickname = guild.and_then(|guild| self.per_guild.get(&guild)).map(|form| &form.value);
        nickname.or(self.global_name.as_ref()).unwrap_or(&self.username)
    }

    fn should_include(&self, id: Id, query: &SearchQuery) -> bool {
        if query.blacklist.contains(&id) {
            return false;
        }
        query.whitelist.contains(&id)
            || ((!query.filters.friends || self.is_friend) && query.filters.guild.is_none_or(|guild| self.guilds.contains(&guild)))
    }

    /// Their best name for the query, and how good it is.
    fn best_form(&self, guild: Option<Id>, lowered_query: &str, stripped_query: Option<&str>) -> Option<(&SearchForm, f64)> {
        let in_guilds = self.per_guild.iter().filter(|(id, _)| guild.is_none_or(|guild| guild == **id)).map(|(_, form)| form);
        let mut best: Option<(&SearchForm, f64)> = None;
        for form in self.named.iter().chain(in_guilds) {
            let score = form.score(lowered_query, stripped_query);
            if score > best.map_or(0.0, |(_, score)| score) {
                best = Some((form, score));
            }
        }
        best
    }
}

/// The people by id, in the order in which they became known.
#[derive(Default)]
pub(super) struct UserIndex(IndexMap<Id, IndexedUser, FxBuildHasher>);

impl UserIndex {
    /// `executeSearch`
    pub fn search(&self, search: &SearchQuery) -> Vec<MemberSearchResult> {
        let limit = search.limit.min(MAX_SEARCH_RESULTS);
        if limit == 0 {
            return Vec::new();
        }
        let guild = search.filters.guild;
        let query_id = Id::parse(&search.query).filter(|id| id.to_string() == *search.query);
        let lowered = search.query.to_lowercase();
        let stripped = strip_combining_marks(&lowered);
        let mut hits = Vec::new();
        for (&id, user) in self.0.iter().filter(|(id, user)| user.should_include(**id, search)) {
            let (rank_label, score) = if search.query.is_empty() {
                (user.fallback_label(guild), 0.0)
            } else {
                let booster = search.boosters.get(&id).copied().unwrap_or(1.0);
                if query_id == Some(id) {
                    (user.fallback_label(guild), SCORE_EXACT_PREFIX * booster)
                } else {
                    let Some((form, score)) = user.best_form(guild, &lowered, stripped.as_deref()) else { continue };
                    (form.value.as_str(), score * booster)
                }
            };
            insert_search_result(&mut hits, SearchResult { id, user, rank_label, score }, limit);
        }
        let found = |hit: SearchResult| MemberSearchResult { id: hit.id, username: hit.user.username.clone(), is_bot: hit.user.is_bot };
        hits.into_iter().map(found).collect()
    }

    /// Answers whether the person was or is a friend now where it matters, and in which communities they are now
    /// or were until now. `None`: unknown and only to be removed.
    fn apply(&mut self, update: TransformedMember) -> Option<(bool, Vec<Id>)> {
        if update.remove_guild.is_some() && !self.0.contains_key(&update.id) {
            return None;
        }
        let user = self.0.entry(update.id).or_default();
        let was_friend = user.is_friend;
        if update.remove_guild.is_none() || user.username.is_empty() {
            user.username = update.username;
        }
        if let Some(name) = update.global_name {
            user.global_name = name.filter(|name| !name.is_empty());
        }
        user.is_bot = update.is_bot.unwrap_or(user.is_bot);
        user.is_friend = update.is_friend.unwrap_or(user.is_friend);
        if let Some((guild, nick)) = update.guild {
            user.guilds.insert(guild);
            match nick.filter(|nick| !nick.is_empty()) {
                Some(nick) => {
                    user.per_guild.insert(guild, SearchForm::new(nick));
                }
                None => {
                    user.per_guild.shift_remove(&guild);
                }
            }
        }
        if let Some(guild) = update.remove_guild {
            user.guilds.remove(&guild);
            user.per_guild.shift_remove(&guild);
        }
        user.named = [Some(user.username.clone()).filter(|name| !name.is_empty()), user.global_name.clone()]
            .into_iter()
            .flatten()
            .map(SearchForm::new)
            .collect();
        Some((user.is_friend || was_friend, user.guilds.iter().copied().chain(update.remove_guild).collect()))
    }
}

type PostResults = Rc<dyn Fn(Vec<MemberSearchResult>, u32)>;

struct ActiveQuery {
    query: SearchQuery,
    post: PostResults,
}

/// `uuid` of the source is the number of the search context here.
#[derive(Default)]
pub(super) struct MemberSearchWorker {
    index: RefCell<UserIndex>,
    active_queries: RefCell<IndexMap<u32, ActiveQuery, FxBuildHasher>>,
    pending_searches: RefCell<Vec<u32>>,
    debounce: RefCell<Option<Timer>>,
}

impl MemberSearchWorker {
    /// `SEARCH_BEGIN`: answers through `post`, now and after changes of the people.
    pub fn register_query(&self, uuid: u32, query: SearchQuery, post: PostResults) {
        self.active_queries.borrow_mut().insert(uuid, ActiveQuery { query, post });
        self.execute(uuid);
    }

    /// `SEARCH_CANCEL`
    pub fn unregister_query(&self, uuid: u32) {
        self.active_queries.borrow_mut().shift_remove(&uuid);
        self.pending_searches.borrow_mut().retain(|pending| *pending != uuid);
    }

    fn execute(&self, uuid: u32) {
        let (results, generation, post) = {
            let queries = self.active_queries.borrow();
            let Some(active) = queries.get(&uuid) else { return };
            (self.index.borrow().search(&active.query), active.query.generation, active.post.clone())
        };
        post(results, generation);
    }

    /// `INGEST_DIRECTORY`
    pub fn apply_user_updates(self: &Rc<Self>, users: Vec<TransformedMember>) {
        let has_queries = !self.active_queries.borrow().is_empty();
        let mut is_known = false;
        let mut touches_friends = false;
        let mut updated_guilds = FxHashSet::default();
        {
            let mut index = self.index.borrow_mut();
            for user in users {
                let Some((is_friend, guilds)) = index.apply(user) else { continue };
                if has_queries {
                    is_known = true;
                    touches_friends |= is_friend;
                    updated_guilds.extend(guilds);
                }
            }
        }
        if !is_known {
            return;
        }
        {
            let mut pending = self.pending_searches.borrow_mut();
            for (uuid, active) in self.active_queries.borrow().iter() {
                let filters = active.query.filters;
                let is_interested =
                    (touches_friends && filters.friends) || filters.guild.is_none_or(|guild| updated_guilds.contains(&guild));
                if is_interested && !pending.contains(uuid) {
                    pending.push(*uuid);
                }
            }
            if pending.is_empty() {
                return;
            }
        }
        let worker = Rc::downgrade(self);
        let timer = after(DEBOUNCE_MS, move || {
            if let Some(worker) = worker.upgrade() {
                worker.execute_pending();
            }
        });
        self.debounce.replace(timer);
    }

    pub fn execute_pending(&self) {
        for uuid in self.pending_searches.take() {
            self.execute(uuid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: u64, username: &'static str, global_name: Option<&'static str>) -> TransformedMember {
        let global_name = Some(global_name.map(Str::Static));
        TransformedMember { id: Id(id), username: username.into(), global_name, is_friend: Some(false), ..Default::default() }
    }

    #[test]
    fn ranks_people() {
        let mut index = UserIndex::default();
        index.apply(person(1, "xanna", None));
        index.apply(person(2, "zed", Some("Anna B")));
        index.apply(TransformedMember { guild: Some((Id(7), Some("Ann-Marie".into()))), ..person(3, "mm", None) });
        index.apply(person(4, "a-n-x-n", None));
        index.apply(person(5, "bob", None));
        let search = |query: &'static str, change: fn(&mut SearchQuery)| {
            let mut search = SearchQuery { query: query.into(), limit: 10, ..Default::default() };
            change(&mut search);
            index.search(&search).iter().map(|hit| hit.id.0).collect::<Vec<_>>()
        };
        assert_eq!(search("ANN", |_| {}), [3, 2, 1, 4], "beginning, inside, letters in order; then by the name that fits");
        assert_eq!(search("ann", |search| search.limit = 2), [3, 2]);
        assert_eq!(search("ann", |search| search.boosters = [(Id(1), 3.0)].into_iter().collect()), [1, 3, 2, 4]);
        assert_eq!(search("ann", |search| search.filters.guild = Some(Id(7))), [3]);
        assert_eq!(search("ann", |search| { search.filters.friends = true; search.whitelist.insert(Id(4)); }), [4]);
        assert_eq!(search("ann", |search| { search.blacklist.insert(Id(2)); }), [3, 1, 4]);
        assert_eq!(search("5", |_| {}), [5]);
        assert_eq!(search("", |_| {}), [4, 2, 5, 3, 1], "by the name that is shown");
        assert_eq!(search("", |search| search.filters.guild = Some(Id(7))), [3]);
    }

    #[test]
    fn leaves_a_community_and_keeps_the_name() {
        let mut index = UserIndex::default();
        assert!(index.apply(TransformedMember { id: Id(1), remove_guild: Some(Id(7)), ..Default::default() }).is_none());
        index.apply(TransformedMember { guild: Some((Id(7), Some("Nick".into()))), ..person(1, "anna", None) });
        let (_, guilds) = index.apply(TransformedMember { id: Id(1), remove_guild: Some(Id(7)), ..Default::default() }).unwrap();
        assert_eq!(guilds, [Id(7)]);
        let search = |query: &'static str| index.search(&SearchQuery { query: query.into(), limit: 10, ..Default::default() });
        assert_eq!((search("nick").len(), search("anna")[0].username.as_str()), (0, "anna"));
    }
}
