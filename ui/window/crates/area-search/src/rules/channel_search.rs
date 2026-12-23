// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/state/ChannelSearch.ts with SearchStateMachine.ts, SearchResultsUtils.ts and
// channel_view/useChannelSearchState.ts

//! The search of every channel or community: what is written, what was asked, and what came back.

use super::search_utils::{parse_with_segments, FoundMessages, MessageSearchParams, Scope, SearchSegment};
use base::{Id, Str};
use editor::core::wide::Wide;
use rx::Obs;
use state::{selected_guild, Channel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SortMode {
    Newest,
    Oldest,
    Relevant,
}

pub type Segments = Rc<Vec<SearchSegment>>;

#[derive(Clone, Default)]
pub enum SearchState {
    #[default]
    Idle,
    Loading,
    /// The server reads the channel for the first time; how often it was asked again.
    Indexing(u32),
    Success(FoundMessages),
    Error(Str),
}
impl PartialEq for SearchState {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Idle, Self::Idle) | (Self::Loading, Self::Loading) => true,
            (Self::Indexing(a), Self::Indexing(b)) => a == b,
            (Self::Error(a), Self::Error(b)) => a == b,
            (Self::Success(a), Self::Success(b)) => Rc::ptr_eq(&a.messages, &b.messages),
            _ => false,
        }
    }
}

/// What the results on screen answer.
#[derive(Clone, PartialEq)]
pub struct Search {
    pub query: Wide,
    pub segments: Segments,
    pub refresh_key: u32,
    pub scope: Scope,
    pub sort_mode: SortMode,
}

#[derive(Default)]
pub struct SearchContext {
    pub query: Obs<Wide>,
    pub segments: Obs<Segments>,
    pub active_query: Obs<Wide>,
    pub active_segments: Obs<Segments>,
    pub is_active: Obs<bool>,
    /// Submitted, but nothing of it can be asked.
    pub unsearchable_query: Obs<Str>,
    /// Counts the submits, so that the same query is asked again.
    pub refresh_key: Obs<u32>,
    pub state: Obs<SearchState>,
    pub last: Obs<Option<Search>>,
    pub scope: Obs<Scope>,
    pub scroll_position: Cell<f64>,
}

impl SearchContext {
    pub fn set_input(&self, query: Wide, segments: Vec<SearchSegment>) {
        rx::batch(|| {
            self.query.set(query);
            self.segments.set(Rc::new(segments));
        });
    }

    pub fn submit(&self, query: Wide, segments: Segments, context_id: Id, guild_id: Option<Id>) {
        let is_asked = self.active_query.get_untracked() == query;
        if is_asked && matches!(self.state.get_untracked(), SearchState::Loading) {
            return;
        }
        let params = parse_with_segments(&query, &segments, Some(context_id), guild_id);
        rx::batch(|| {
            self.query.set(query.clone());
            self.segments.set(segments.clone());
            if params != MessageSearchParams::default() {
                self.active_query.set(query);
                self.active_segments.set(segments);
                self.unsearchable_query.set(Str::default());
            } else if !query.trim().is_empty() {
                self.active_query.set(Wide::default());
                self.active_segments.set(Segments::default());
                self.unsearchable_query.set(query.text().into());
                self.last.set(None);
                self.state.set(SearchState::Idle);
            } else {
                return;
            }
            self.is_active.set(true);
            self.refresh_key.update(|key| *key += 1);
        });
    }

    pub fn close(&self) {
        rx::batch(|| {
            self.set_input(Wide::default(), Vec::new());
            self.active_query.set(Wide::default());
            self.active_segments.set(Segments::default());
            self.unsearchable_query.set(Str::default());
            self.is_active.set(false);
            self.refresh_key.set(0);
            self.last.set(None);
        });
    }
}

#[derive(Default)]
pub struct ChannelSearchStore {
    contexts: RefCell<HashMap<Id, Rc<SearchContext>>>,
}
rx::store!(pub fn channel_search() -> ChannelSearchStore = ChannelSearchStore::default(););

pub fn start() {
    state::app::resettable_states::register("ChannelSearch", || channel_search().contexts.borrow_mut().clear());
}

impl ChannelSearchStore {
    pub fn get_context(&self, id: Id) -> Rc<SearchContext> {
        self.contexts.borrow_mut().entry(id).or_default().clone()
    }

    pub fn of(&self, channel: &Channel) -> Rc<SearchContext> {
        self.get_context(get_channel_search_context_id(channel))
    }
}

/// A community has one search, a direct message its own.
pub fn get_channel_search_context_id(channel: &Channel) -> Id {
    let is_guild = selected_guild().selected_guild_id().is_some_and(|id| id != Id::ME);
    channel.guild_id.filter(|id| is_guild && *id != Id::ME).unwrap_or(channel.id)
}
