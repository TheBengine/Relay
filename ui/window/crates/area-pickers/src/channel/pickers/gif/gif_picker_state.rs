// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerState.ts

use super::gif_picker_state_machine::{sanitize_search_term, trim_search_term, Asked, Event, Machine, View};
use host::timers::Timer;
use state::expressions::gif_commands::{self, Gif, GifFeatured};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use view::js_sys;
use view::prelude::{batch, untracked, Obs, Str};

const SEARCH_WAIT: Wait = Wait { ms: 350.0, at_most: 1000.0 };
const SUGGEST_WAIT: Wait = Wait { ms: 250.0, at_most: 900.0 };
const LOADING_SKELETON_DELAY_MS: f64 = 800.0;

#[derive(Clone, Copy)]
struct Wait {
    ms: f64,
    at_most: f64,
}

/// `lodash.debounce` with `maxWait`.
#[derive(Default)]
struct Waiting {
    since: Cell<Option<f64>>,
    timer: RefCell<Option<Timer>>,
}
impl Waiting {
    fn begin(&self, wait: Wait, run: impl FnOnce() + 'static) {
        let now = js_sys::Date::now();
        let since = self.since.get().unwrap_or(now);
        self.since.set(Some(since));
        let left = (since + wait.at_most - now).clamp(0.0, wait.ms);
        self.timer.replace(Some(Timer::after(left, run)));
    }
    fn cancel(&self) {
        self.since.set(None);
        self.timer.take();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SkeletonMode {
    #[default]
    None,
    Delayed,
    Immediate,
}

type Gifs = Rc<Vec<Rc<Gif>>>;

#[derive(Default)]
pub struct GifPickerState {
    this: Weak<GifPickerState>,
    featured: Obs<Rc<GifFeatured>>,
    gifs: Obs<Gifs>,
    suggestions: Obs<Rc<[Str]>>,
    featured_favorite_preview_seed: Obs<f64>,
    loading_skeleton_epoch: Obs<u32>,
    machine: Obs<Machine>,
    disposed: Cell<bool>,
    request_sequence: Cell<u32>,
    /// What trending and the categories of the front page gave.
    results: RefCell<HashMap<Option<Str>, Gifs>>,
    skeleton_timer: RefCell<Option<Timer>>,
    pending_skeleton: Cell<SkeletonMode>,
    search: Waiting,
    suggest: Waiting,
}

fn has_content(featured: &GifFeatured) -> bool {
    !featured.categories.is_empty() || !featured.gifs.is_empty()
}

impl GifPickerState {
    pub fn new() -> Rc<Self> {
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            featured_favorite_preview_seed: Obs::new(js_sys::Math::random()),
            ..Self::default()
        })
    }

    pub fn dispose(&self) {
        self.disposed.set(true);
        self.search.cancel();
        self.suggest.cancel();
        self.skeleton_timer.take();
    }

    // ---- what the window shows ----

    pub fn machine(&self) -> Machine {
        self.machine.get()
    }
    pub fn featured(&self) -> Rc<GifFeatured> {
        self.featured.get()
    }
    pub fn gifs_to_render(&self) -> Gifs {
        if self.machine.with(Machine::is_showing_results) {
            self.gifs.get()
        } else {
            Rc::default()
        }
    }
    pub fn suggestions(&self) -> Rc<[Str]> {
        self.suggestions.get()
    }
    pub fn featured_favorite_preview_seed(&self) -> f64 {
        self.featured_favorite_preview_seed.get()
    }
    pub fn loading_skeleton_key(&self) -> String {
        format!("gif-picker-loading-skeleton-{}", self.loading_skeleton_epoch.get())
    }
    /// The search field's text, as it is now.
    pub fn search_term_now(&self) -> Str {
        untracked(|| self.machine.with(|machine| machine.search_term().clone()))
    }

    // ---- steps ----

    fn now<T>(&self, read: impl FnOnce(&Machine) -> T) -> T {
        untracked(|| self.machine.with(read))
    }

    fn transition(&self, event: Event) {
        let had_skeleton = self.now(Machine::should_show_loading_skeleton);
        self.machine.update(|machine| machine.apply(event));
        if !had_skeleton && self.now(Machine::should_show_loading_skeleton) {
            self.loading_skeleton_epoch.update(|epoch| *epoch += 1);
        }
    }

    fn next_request(&self) -> u32 {
        let request = self.request_sequence.get() + 1;
        self.request_sequence.set(request);
        request
    }

    /// Nothing that waits belongs to the page any more.
    fn leave_page(&self) {
        self.search.cancel();
        self.suggest.cancel();
        self.skeleton_timer.take();
        self.pending_skeleton.set(SkeletonMode::None);
        self.suggestions.set(Rc::default());
    }

    fn open_cached(&self, asked: Asked) -> bool {
        let key = match &asked {
            Asked::Trending => None,
            Asked::Search(term) => Some(term.clone()),
        };
        let Some(cached) = self.results.borrow().get(&key).cloned() else { return false };
        self.transition(Event::CacheOpened { asked, count: cached.len() });
        self.gifs.set(cached);
        true
    }

    pub fn go_to_default_view(&self) {
        batch(|| {
            self.leave_page();
            self.transition(Event::DefaultOpened);
            self.featured_favorite_preview_seed.set(js_sys::Math::random());
        });
    }

    pub fn go_to_favorites(&self) {
        batch(|| {
            self.leave_page();
            self.transition(Event::FavoritesOpened);
        });
    }

    pub fn go_to_trending(&self) {
        let is_there = self.now(|machine| machine.view() == View::Trending && !machine.is_loading());
        if is_there && !self.gifs.get_untracked().is_empty() {
            return;
        }
        batch(|| {
            self.leave_page();
            if self.open_cached(Asked::Trending) {
                return;
            }
            let request = self.next_request();
            self.transition(Event::TrendingRequested { request });
            self.fetch(request, Asked::Trending, true);
        });
    }

    pub fn go_to_category(&self, term: &str) {
        let search_term = sanitize_search_term(term);
        let trimmed = trim_search_term(&search_term);
        batch(|| {
            self.leave_page();
            if trimmed.is_empty() {
                self.transition(Event::SearchCleared);
                return;
            }
            if self.open_cached(Asked::Search(trimmed.clone())) {
                return;
            }
            self.transition(Event::SearchTermChanged { term: search_term, shows_skeleton: true });
            self.perform_search(trimmed, SkeletonMode::Immediate, true);
        });
    }

    pub fn ensure_featured_loaded(&self) {
        let is_there = untracked(|| has_content(&self.featured.get()));
        if is_there || self.now(Machine::view) != View::Default {
            return;
        }
        let request = self.next_request();
        self.transition(Event::FeaturedRequested { request, has_content: false });
        let this = self.this.clone();
        view::spawn(async move {
            let answer = gif_commands::get_featured().await;
            let Some(this) = this.upgrade().filter(|this| !this.disposed.get()) else { return };
            batch(|| match answer {
                Ok(featured) if this.now(|machine| machine.is_active_featured(request)) => {
                    this.transition(Event::FeaturedSucceeded { request, has_content: has_content(&featured) });
                    this.featured.set(featured);
                }
                Ok(_) => {}
                Err(_) => this.transition(Event::FeaturedFailed { request }),
            });
        });
    }

    /// `keeps`: the next visit of the category shows it at once.
    fn fetch(&self, request: u32, asked: Asked, keeps: bool) {
        let this = self.this.clone();
        view::spawn(async move {
            let answer = match &asked {
                Asked::Trending => gif_commands::get_trending().await,
                Asked::Search(term) => gif_commands::search(term).await,
            };
            let Some(this) = this.upgrade().filter(|this| !this.disposed.get()) else { return };
            batch(|| match answer {
                Ok(results) if this.now(|machine| machine.is_active(request, &asked)) => {
                    let results = Rc::new(results);
                    this.skeleton_timer.take();
                    this.transition(Event::Succeeded { request, asked: asked.clone(), count: results.len() });
                    this.gifs.set(results.clone());
                    if keeps {
                        let key = if let Asked::Search(term) = asked { Some(term) } else { None };
                        this.results.borrow_mut().insert(key, results);
                    }
                }
                Ok(_) => {}
                Err(_) => {
                    this.skeleton_timer.take();
                    this.transition(Event::Failed { request, asked });
                }
            });
        });
    }

    pub fn set_search_term(&self, term: &str) {
        let search_term = sanitize_search_term(term);
        let trimmed = trim_search_term(&search_term);
        batch(|| {
            if trimmed.is_empty() {
                self.leave_page();
                self.transition(Event::SearchCleared);
                return;
            }
            self.skeleton_timer.take();
            let keeps_results =
                self.now(|machine| !machine.should_show_loading_skeleton() && machine.is_showing_search_results());
            let mode = if keeps_results { SkeletonMode::Delayed } else { SkeletonMode::Immediate };
            self.pending_skeleton.set(mode);
            self.transition(Event::SearchTermChanged { term: search_term, shows_skeleton: !keeps_results });
            let this = self.this.clone();
            let run = move |this: Weak<Self>, then: fn(&Self)| {
                if let Some(this) = this.upgrade() {
                    then(&this)
                }
            };
            self.search.begin(SEARCH_WAIT, {
                let this = this.clone();
                move || run(this, Self::flush_search)
            });
            self.suggest.begin(SUGGEST_WAIT, move || run(this, Self::perform_suggest));
        });
    }

    /// Searches now.
    pub fn flush_search(&self) {
        self.search.cancel();
        let term = trim_search_term(&self.search_term_now());
        if !term.is_empty() {
            batch(|| self.perform_search(term, self.pending_skeleton.get(), false));
        }
    }

    fn perform_search(&self, term: Str, mode: SkeletonMode, keeps: bool) {
        let request = self.next_request();
        let shows_skeleton = mode == SkeletonMode::Immediate;
        self.transition(Event::SearchRequested { request, term: term.clone(), shows_skeleton });
        let asked = Asked::Search(term);
        let timer = (mode == SkeletonMode::Delayed).then(|| {
            let (this, asked) = (self.this.clone(), asked.clone());
            Timer::after(LOADING_SKELETON_DELAY_MS, move || {
                if let Some(this) = this.upgrade() {
                    batch(|| this.transition(Event::LoadingSkeletonElapsed { request, asked }));
                }
            })
        });
        self.skeleton_timer.replace(timer);
        self.pending_skeleton.set(SkeletonMode::None);
        self.fetch(request, asked, keeps);
    }

    fn perform_suggest(&self) {
        self.suggest.cancel();
        let term = trim_search_term(&self.search_term_now());
        if term.is_empty() {
            self.suggestions.set(Rc::default());
            return;
        }
        let request = self.next_request();
        self.transition(Event::SuggestRequested { request, term: term.clone() });
        let this = self.this.clone();
        view::spawn(async move {
            let answer = gif_commands::suggest(&term).await;
            let Some(this) = this.upgrade().filter(|this| !this.disposed.get()) else { return };
            let is_active = this.now(|machine| machine.is_active_suggest(request, &term));
            batch(|| {
                if let (true, Ok(suggestions)) = (is_active, &answer) {
                    this.suggestions.set(suggestions.clone().into());
                }
                if is_active || answer.is_err() {
                    this.transition(Event::SuggestEnded { request, term });
                }
            });
        });
    }
}
