// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/platform/components/router/RouterCore.ts

use crate::history::{history, BrowserHistory};
use crate::pattern::Params;
use crate::route::{Entered, Match, Redirect, Route, RouteContext};
use crate::utils::path_of;
use host::log::Logger;
use rx::Obs;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use view::{dom, Str};
use wasm_bindgen::JsValue;
use web_sys::{ScrollToOptions, Url};

static LOG: Logger = Logger::new("Router");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scroll {
    Preserve,
    Top,
}

/// Where to. `"...".into()` for a plain address.
#[derive(Clone, Default, PartialEq)]
pub struct To {
    pub to: Str,
    /// In place of what `to` itself has behind its `?`.
    pub search: Option<Vec<(Str, Str)>>,
    pub hash: Option<Str>,
}
impl To {
    pub fn path(to: impl Into<Str>) -> Self {
        Self { to: to.into(), search: None, hash: None }
    }
}
impl From<&str> for To {
    fn from(to: &str) -> Self {
        Self::path(to.to_string())
    }
}

#[derive(Clone, Default)]
pub struct NavigateOptions {
    pub replace: bool,
    /// Kept with the entry; without one the present entry's goes along.
    pub state: Option<JsValue>,
    pub scroll: Option<Scroll>,
}

#[derive(Clone)]
pub struct RouterState {
    pub location: Url,
    /// From the root to the page; empty when nothing fits.
    pub matches: Rc<[Match]>,
    pub history_state: JsValue,
}
impl RouterState {
    /// The placeholders of the page itself.
    pub fn params(&self) -> Params {
        self.matches.last().map(|m| m.params.clone()).unwrap_or_default()
    }
}

struct Step {
    replace: bool,
    scroll: Scroll,
    history_state: JsValue,
    is_pop: bool,
    force_enter: bool,
}

pub struct Router {
    routes: Vec<Rc<Route>>,
    /// Those with an address, the most exact first.
    ordered: Vec<Rc<Route>>,
    not_found: &'static str,
    history: Rc<BrowserHistory>,
    state: Obs<Rc<RouterState>>,
    listeners: RefCell<Vec<Rc<dyn Fn()>>>,
    heard: Cell<Option<u32>>,
    skip_next_history: Cell<bool>,
}

fn normalize(url: Url) -> Url {
    let path = url.pathname();
    if path.len() > 1 && path.ends_with('/') {
        let trimmed = path.trim_end_matches('/');
        url.set_pathname(if trimmed.is_empty() { "/" } else { trimmed });
    }
    url
}
fn copy(url: &Url) -> Url {
    Url::new(&url.href()).unwrap_or_else(|_| url.clone())
}

impl Router {
    /// `root` with every other route below it. The guards of the first address run at once.
    pub fn new(root: Route, not_found: &'static str) -> Rc<Self> {
        let mut routes = Vec::new();
        root.flatten(None, &mut routes);
        let mut ordered: Vec<_> = routes.iter().filter(|r| r.has_path()).cloned().collect();
        ordered.sort_by_key(|r| (r.pattern().rank(), r.parent.is_none()));
        let history = history();
        let (here, history_state) = (history.url(), history.state());
        let location = normalize(copy(&here));
        if location.href() != here.href() {
            history.replace(copy(&location), history_state.clone());
        }
        let first = RouterState { location: location.clone(), matches: Rc::new([]), history_state: history_state.clone() };
        let this = Rc::new(Self {
            routes,
            ordered,
            not_found,
            history,
            state: Obs::new(Rc::new(first)),
            listeners: RefCell::default(),
            heard: Cell::new(None),
            skip_next_history: Cell::new(false),
        });
        let matches = this.match_url(&location, true);
        this.state.set_always(Rc::new(RouterState { location: location.clone(), matches, history_state: history_state.clone() }));
        let weak = Rc::downgrade(&this);
        this.heard.set(Some(this.history.listen(move |url, state| {
            let Some(router) = weak.upgrade() else { return };
            if !router.skip_next_history.replace(false) {
                router.popped(url, state);
            }
        })));
        this.transition(
            location,
            Step { replace: true, scroll: Scroll::Preserve, history_state, is_pop: true, force_enter: true },
        );
        this
    }

    /// The newest state; a component or reaction that reads it follows it.
    pub fn state(&self) -> Rc<RouterState> {
        self.state.get()
    }
    /// Called right after every move, before components draw.
    pub fn subscribe(&self, heard: impl Fn() + 'static) {
        self.listeners.borrow_mut().push(Rc::new(heard));
    }
    pub fn destroy(&self) {
        if let Some(id) = self.heard.take() {
            self.history.unlisten(id);
        }
        self.listeners.borrow_mut().clear();
    }

    fn now(&self) -> Rc<RouterState> {
        self.state.get_untracked()
    }
    fn set(&self, location: Url, matches: Rc<[Match]>, history_state: JsValue) {
        rx::batch(|| {
            self.state.set_always(Rc::new(RouterState { location, matches, history_state }));
            let listeners = self.listeners.borrow().clone();
            for heard in listeners {
                heard();
            }
        });
    }

    pub fn resolve_to(&self, to: &To, from: Option<&Url>) -> Option<Url> {
        let base = from.cloned().unwrap_or_else(|| self.now().location.clone());
        let url = Url::new_with_base(&to.to, &base.href()).ok()?;
        if let Some(search) = &to.search {
            url.set_search("");
            for (name, value) in search {
                url.search_params().set(name, value);
            }
        }
        if let Some(hash) = to.hash.as_ref().filter(|hash| !hash.is_empty()) {
            url.set_hash(hash);
        }
        Some(normalize(url))
    }
    pub fn can_handle(&self, to: &To, from: Option<&Url>) -> bool {
        let base = from.cloned().unwrap_or_else(|| self.now().location.clone());
        self.resolve_to(to, Some(&base))
            .is_some_and(|url| url.origin() == base.origin() && !self.match_url(&url, false).is_empty())
    }

    pub fn navigate(self: &Rc<Self>, to: &To, options: NavigateOptions) {
        let Some(url) = self.resolve_to(to, None) else {
            return LOG.error(format!("not an address: {}", to.to));
        };
        let history_state = options.state.unwrap_or_else(|| self.now().history_state.clone());
        self.transition(
            url,
            Step {
                replace: options.replace,
                scroll: options.scroll.unwrap_or(Scroll::Top),
                history_state,
                is_pop: false,
                force_enter: false,
            },
        );
    }

    fn popped(self: &Rc<Self>, url: Url, history_state: JsValue) {
        let normalized = normalize(copy(&url));
        if normalized.href() != url.href() {
            self.history.replace(normalized, history_state);
            return;
        }
        let step = Step { replace: false, scroll: Scroll::Preserve, history_state, is_pop: true, force_enter: false };
        self.transition(normalized, step);
    }

    fn route(&self, id: &str) -> Option<&Rc<Route>> {
        self.routes.iter().find(|r| r.id == id)
    }

    fn match_url(&self, url: &Url, or_not_found: bool) -> Rc<[Match]> {
        let path = url.pathname();
        for route in &self.ordered {
            let Some(params) = route.pattern().exec(&path) else { continue };
            let mut chain = vec![Match { route: route.clone(), params }];
            let mut current = route;
            while let Some(parent) = current.parent.and_then(|id| self.route(id)) {
                let params = parent.pattern().exec(&path).unwrap_or_default();
                chain.push(Match { route: parent.clone(), params });
                current = parent;
            }
            chain.reverse();
            return chain.into();
        }
        match self.route(self.not_found) {
            Some(route) if or_not_found => Rc::new([Match { route: route.clone(), params: Params::default() }]),
            _ => Rc::new([]),
        }
    }

    fn transition(self: &Rc<Self>, url: Url, step: Step) {
        let before = self.now();
        let left: &[Match] = if step.force_enter { &[] } else { &before.matches };
        let next = self.match_url(&url, true);
        let state = if step.history_state.is_null() || step.history_state.is_undefined() {
            before.history_state.clone()
        } else {
            step.history_state
        };
        let same = |a: &Match, b: &Match| a.route.id == b.route.id && a.params == b.params;
        let kept = left.iter().zip(next.iter()).take_while(|(a, b)| same(a, b)).count();
        for entered in &next[kept..] {
            let Some(guard) = entered.route.enter.clone() else { continue };
            let context = RouteContext {
                url: url.clone(),
                params: entered.params.clone(),
                state: state.clone(),
                matches: next.clone(),
                router: self.clone(),
            };
            match guard(&context) {
                Entered::Stay => {}
                Entered::Redirect(Redirect { to, replace }) => {
                    let Some(url) = self.resolve_to(&to, Some(&url)) else { return };
                    let step =
                        Step { replace, scroll: step.scroll, history_state: state, is_pop: false, force_enter: false };
                    return self.transition(url, step);
                }
                Entered::NotFound => {
                    let route = self.route(self.not_found).cloned();
                    let matches = route.map(|route| Match { route, params: Params::default() }).into_iter().collect();
                    return self.set(url, matches, state);
                }
            }
        }
        for gone in left[kept.min(left.len())..].iter().rev() {
            if let Some(leave) = gone.route.leave.clone() {
                leave(&RouteContext {
                    url: before.location.clone(),
                    params: gone.params.clone(),
                    state: before.history_state.clone(),
                    matches: before.matches.clone(),
                    router: self.clone(),
                });
            }
        }
        if !step.is_pop {
            self.skip_next_history.set(true);
            if step.replace || path_of(&before.location) == path_of(&url) {
                self.history.replace(url.clone(), state.clone());
            } else {
                self.history.push(url.clone(), state.clone());
            }
        }
        self.set(url.clone(), next, state);
        if step.scroll == Scroll::Preserve {
            return;
        }
        view::queue_microtask(move || {
            let hash = url.hash();
            let target = hash.strip_prefix('#').filter(|id| !id.is_empty());
            if let Some(element) = target.and_then(|id| dom::document().get_element_by_id(id)) {
                return element.scroll_into_view();
            }
            let top = ScrollToOptions::new();
            top.set_top(0.0);
            top.set_left(0.0);
            dom::window().scroll_to_with_scroll_to_options(&top);
        });
    }
}
