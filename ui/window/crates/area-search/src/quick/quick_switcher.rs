// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/search/state/QuickSwitcher.tsx

//! What the quick switcher shows. It holds nothing while it is closed.

use super::candidates::build_candidate_sets;
use super::entry::*;
use super::generators::*;
use super::quick_switcher_modal::QuickSwitcherModal;
use base::{tr, Id, Str};
use rx::{Disposer, Obs};
use shared::destination_search_sources::{build_forward_search_candidates, ForwardSearchCandidates};
use state::member::member_search::{member_search, SearchContext as MemberSearchContext};
use state::navigation::app_links::{is_app_protocol_url, is_internal_channel_host, parse_channel_link};
use state::{channels, guild_members, users, GuildMember};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use ui::commands::modal_commands;
use view::prelude::*;

pub const QUICK_SWITCHER_OVERLAY_ID: &str = "nav_quick_switcher";
const MEMBER_SEARCH_LIMIT: usize = 25;

#[derive(Default)]
pub struct QuickSwitcher {
    pub is_open: Obs<bool>,
    pub query: Obs<Str>,
    pub results: Obs<Results>,
    pub selected_index: Obs<Option<usize>>,
    pub is_loading_member_results: Obs<bool>,
    sets: RefCell<Option<Rc<super::candidates::CandidateSets>>>,
    sources: RefCell<Option<Rc<ForwardSearchCandidates>>>,
    member_search: RefCell<Option<MemberSearchContext>>,
    member_fetch: RefCell<Option<Timer>>,
    member_fetches: Cell<u32>,
    members: RefCell<Vec<Rc<GuildMember>>>,
    watch: RefCell<Option<Disposer>>,
}

#[derive(Clone, Default)]
pub struct Results(pub Rc<Vec<Entry>>);
impl PartialEq for Results {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

rx::store!(pub fn quick_switcher() -> QuickSwitcher = QuickSwitcher::default(););

pub fn start() {
    state::app::resettable_states::register("QuickSwitcher", || quick_switcher().hide());
}

/// A pasted address: where it leads.
fn link_result(query: &str) -> Option<Entry> {
    let subtitle = Some(Str::from(query.to_owned()));
    if is_app_protocol_url(query) {
        return Some(Entry::new("link-open", tr!("Open link"), subtitle, Target::DeepLink(query.to_owned().into())));
    }
    let path = match parse_channel_link(query) {
        Some(link) => {
            let guild = link.guild.unwrap_or(Id::ME);
            let message = link.message.map(|id| format!("/{id}")).unwrap_or_default();
            format!("/channels/{guild}/{}{message}", link.channel)
        }
        None => {
            let url = web::Url::new(query).ok().filter(|url| is_internal_channel_host(&url.host()))?;
            Some(format!("/channels/{}", Id::ME)).filter(|path| url.pathname().trim_end_matches('/') == path)?
        }
    };
    Some(Entry::new("link-jump", tr!("Go to message"), subtitle, Target::Link(path.into())))
}

impl QuickSwitcher {
    pub fn show(&'static self) {
        if self.is_open.get_untracked() {
            return;
        }
        self.forget_candidates();
        rx::batch(|| {
            self.is_open.set(true);
            self.set_results(rx::untracked(|| self.compute(&Str::default())));
        });
        modal_commands::push_with_key(|| jsx! { <QuickSwitcherModal /> }, QUICK_SWITCHER_OVERLAY_ID);
        // The source is told by each of the server's events that changes a channel or this user.
        let watched = || (channels().all_channels(), users().current_user());
        self.watch.replace(Some(rx::reaction(watched, move |_, _| self.recompute(true))));
    }

    pub fn hide(&self) {
        if !self.is_open.get_untracked() {
            return;
        }
        self.watch.take();
        self.forget_candidates();
        self.stop_member_search();
        rx::batch(|| {
            self.is_open.set(false);
            self.query.set(Str::default());
            self.set_results(Vec::new());
        });
        modal_commands::pop_with_key(QUICK_SWITCHER_OVERLAY_ID);
    }

    pub fn toggle(&'static self) {
        if self.is_open.get_untracked() { self.hide() } else { self.show() }
    }

    fn forget_candidates(&self) {
        self.sets.take();
        self.sources.take();
    }

    fn set_results(&self, results: Vec<Entry>) {
        self.selected_index.set(get_first_selectable_index(&results));
        self.results.set(Results(Rc::new(results)));
    }

    fn context(&self) -> SearchContext {
        let sets = self.sets.borrow_mut().get_or_insert_with(|| Rc::new(build_candidate_sets())).clone();
        let sources = || Rc::new(build_forward_search_candidates(true));
        SearchContext { sets, sources: self.sources.borrow_mut().get_or_insert_with(sources).clone() }
    }

    fn compute(&self, query: &str) -> Vec<Entry> {
        let (mode, search) = parse_prefix(query);
        if let Some(mode) = mode {
            return generate_query_mode_results(mode, search, &self.context(), &self.members.borrow());
        }
        if search.is_empty() {
            return generate_default_results();
        }
        let mut results: Vec<Entry> = link_result(query).into_iter().collect();
        results.extend(generate_general_results(search, &self.context()));
        results
    }

    pub fn search(&'static self, query: Str) {
        if !self.is_open.get_untracked() {
            return;
        }
        rx::untracked(|| rx::batch(|| {
            self.set_results(self.compute(&query));
            self.query.set(query.clone());
            self.search_members(&query);
        }));
    }

    fn stop_member_search(&self) {
        if let Some(context) = self.member_search.take() {
            context.destroy();
        }
        self.member_fetch.take();
        self.member_fetches.set(self.member_fetches.get() + 1);
        self.is_loading_member_results.set(false);
        self.members.take();
    }

    /// Members this window does not know yet are asked for while `@` is written.
    fn search_members(&'static self, query: &str) {
        let (mode, search) = parse_prefix(query);
        if mode != Some(Mode::Users) || search.is_empty() {
            self.stop_member_search();
            return;
        }
        let context = self.member_search.borrow().clone();
        let context = context.unwrap_or_else(|| {
            let deliver = move |found: Vec<state::member::member_search::MemberSearchResult>| {
                let members = rx::untracked(|| found.iter().filter_map(|result| resolve_member(result.id)).collect());
                self.members.replace(members);
                if matches!(parse_prefix(&self.query.get_untracked()).0, Some(Mode::Users)) {
                    self.recompute(false);
                }
            };
            let context = member_search().get_search_context(deliver, MEMBER_SEARCH_LIMIT);
            self.member_search.replace(Some(context.clone()));
            context
        });
        let nobody = Default::default;
        context.begin_search(search, Default::default(), nobody(), nobody(), Default::default());
        let guild = get_current_guild_id().filter(|id| !guild_members().is_guild_fully_loaded(*id));
        let fetch = self.member_fetches.get() + 1;
        self.member_fetches.set(fetch);
        self.is_loading_member_results.set(guild.is_some());
        let search = search.to_owned();
        self.member_fetch.replace(guild.map(|guild| {
            Timer::after(300, move || {
                view::spawn(async move {
                    member_search().fetch_members_in_background(&search, &[guild], Some(guild)).await;
                    if self.member_fetches.get() == fetch {
                        self.is_loading_member_results.set(false);
                    }
                });
            })
        }));
    }

    pub fn select(&self, index: usize) {
        let is_selectable = self.results.with(|results| results.0.get(index).is_some_and(|result| !result.is_header()));
        if self.is_open.get_untracked() && is_selectable {
            self.selected_index.set(Some(index));
        }
    }

    pub fn move_selection(&self, down: bool) {
        let results = self.results.get_untracked().0;
        self.selected_index.set(find_next_selectable_index(&results, self.selected_index.get_untracked(), down));
    }

    pub fn selected_result(&self) -> Option<Entry> {
        self.results.get_untracked().0.get(self.selected_index.get_untracked()?).filter(|result| !result.is_header()).cloned()
    }

    /// Something changed under it: the same place stays selected.
    fn recompute(&self, forget_candidates: bool) {
        if !self.is_open.get_untracked() {
            return;
        }
        if forget_candidates {
            self.forget_candidates();
        }
        rx::untracked(|| {
            let previous = self.selected_result().map(|result| result.key());
            let results = self.compute(&self.query.get());
            if has_same_result_identity(&self.results.get().0, &results) {
                return;
            }
            let restored = previous.and_then(|key| results.iter().position(|result| result.key() == key));
            rx::batch(|| {
                self.set_results(results);
                if restored.is_some() {
                    self.selected_index.set(restored);
                }
            });
        });
    }
}
