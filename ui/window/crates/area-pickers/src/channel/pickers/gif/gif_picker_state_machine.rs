// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/pickers/gif/GifPickerStateMachine.ts

use base::Str;

const GIF_PICKER_MAX_SEARCH_TERM_LENGTH: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Default,
    Trending,
    Favorites,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Surface {
    #[default]
    Featured,
    Results,
    Favorites,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ResultStatus {
    #[default]
    Idle,
    Success,
    Empty,
    Error,
}

/// What is asked for; a search with its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Trending,
    Search(Str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ErrorKind {
    Featured,
    Results,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    DefaultOpened,
    FavoritesOpened,
    FeaturedRequested {
        request: u32,
        has_content: bool,
    },
    FeaturedSucceeded {
        request: u32,
        has_content: bool,
    },
    FeaturedFailed {
        request: u32,
    },
    TrendingRequested {
        request: u32,
    },
    /// Results from before.
    CacheOpened {
        asked: Asked,
        count: usize,
    },
    SearchTermChanged {
        term: Str,
        shows_skeleton: bool,
    },
    SearchCleared,
    SearchRequested {
        request: u32,
        term: Str,
        shows_skeleton: bool,
    },
    Succeeded {
        request: u32,
        asked: Asked,
        count: usize,
    },
    Failed {
        request: u32,
        asked: Asked,
    },
    SuggestRequested {
        request: u32,
        term: Str,
    },
    SuggestEnded {
        request: u32,
        term: Str,
    },
    LoadingSkeletonElapsed {
        request: u32,
        asked: Asked,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    view: View,
    search_term: Str,
    surface: Surface,
    has_featured_content: bool,
    is_featured_loading: bool,
    is_results_loading: bool,
    loading_skeleton_visible: bool,
    active_featured_request: Option<u32>,
    active_result_request: Option<(u32, Asked)>,
    active_suggest_request: Option<(u32, Str)>,
    result_is_search: bool,
    result_count: usize,
    result_status: ResultStatus,
    error_kind: Option<ErrorKind>,
}

/// As JavaScript cuts it: by UTF-16 units.
pub fn sanitize_search_term(term: &str) -> Str {
    let mut length = 0;
    let kept = term.chars().take_while(|char| {
        length += char.len_utf16();
        length <= GIF_PICKER_MAX_SEARCH_TERM_LENGTH
    });
    kept.collect::<String>().into()
}

pub fn trim_search_term(term: &str) -> Str {
    sanitize_search_term(term).trim().to_owned().into()
}

impl Machine {
    /// Another page never hears of suggestions or of the front page.
    fn hears(&self, event: &Event) -> bool {
        match event {
            Event::FeaturedRequested { .. }
            | Event::FeaturedSucceeded { .. }
            | Event::FeaturedFailed { .. }
            | Event::SuggestRequested { .. }
            | Event::SuggestEnded { .. } => self.view == View::Default,
            Event::FavoritesOpened | Event::TrendingRequested { .. } => self.view != View::Favorites,
            Event::CacheOpened { asked, .. } | Event::Succeeded { asked, .. } | Event::Failed { asked, .. } => {
                *asked != Asked::Trending || self.view != View::Favorites
            }
            _ => true,
        }
    }

    fn leave_results(&mut self) {
        self.is_results_loading = false;
        self.loading_skeleton_visible = false;
        self.active_result_request = None;
        self.error_kind = None;
    }

    fn show_front(&mut self, term: Str) {
        self.leave_results();
        self.search_term = term;
        self.surface = Surface::Featured;
        self.active_suggest_request = None;
    }

    fn show_results(&mut self, asked: &Asked, count: usize) {
        self.leave_results();
        self.surface = Surface::Results;
        self.result_is_search = *asked != Asked::Trending;
        self.result_count = count;
        self.result_status = if count > 0 { ResultStatus::Success } else { ResultStatus::Empty };
    }

    pub fn is_active(&self, request: u32, asked: &Asked) -> bool {
        self.active_result_request.as_ref().is_some_and(|(active, of)| *active == request && of == asked)
            && match asked {
                Asked::Trending => true,
                Asked::Search(term) => trim_search_term(&self.search_term) == *term,
            }
    }
    pub fn is_active_featured(&self, request: u32) -> bool {
        self.active_featured_request == Some(request)
    }
    pub fn is_active_suggest(&self, request: u32, term: &str) -> bool {
        self.active_suggest_request.as_ref().is_some_and(|(active, of)| *active == request && *of == term)
            && trim_search_term(&self.search_term) == term
    }

    pub fn apply(&mut self, event: Event) {
        if !self.hears(&event) {
            return;
        }
        match event {
            Event::DefaultOpened => {
                self.view = View::Default;
                self.show_front(Str::default());
            }
            Event::FavoritesOpened => {
                self.view = View::Favorites;
                self.show_front(Str::default());
                self.surface = Surface::Favorites;
            }
            Event::FeaturedRequested { request, has_content } => {
                self.active_featured_request = Some(request);
                self.has_featured_content = has_content;
                self.is_featured_loading = true;
                self.error_kind = None;
            }
            Event::FeaturedSucceeded { request, has_content } if self.is_active_featured(request) => {
                self.active_featured_request = None;
                self.has_featured_content = has_content;
                self.is_featured_loading = false;
                self.error_kind = None;
            }
            Event::FeaturedFailed { request } if self.is_active_featured(request) => {
                self.active_featured_request = None;
                self.is_featured_loading = false;
                self.error_kind = Some(ErrorKind::Featured);
            }
            Event::FeaturedSucceeded { .. } | Event::FeaturedFailed { .. } => {}
            Event::TrendingRequested { request } => {
                self.search_term = Str::default();
                self.is_results_loading = true;
                self.loading_skeleton_visible = true;
                self.active_result_request = Some((request, Asked::Trending));
                self.active_suggest_request = None;
                self.error_kind = None;
            }
            Event::CacheOpened { asked, count } => {
                self.view = if asked == Asked::Trending { View::Trending } else { View::Default };
                self.show_results(&asked, count);
                self.active_suggest_request = None;
                self.search_term = match asked {
                    Asked::Trending => Str::default(),
                    Asked::Search(term) => term,
                };
            }
            Event::SearchTermChanged { term, shows_skeleton } => {
                self.view = View::Default;
                if term.trim().is_empty() {
                    self.show_front(term);
                    self.result_status = ResultStatus::Idle;
                    return;
                }
                self.search_term = term;
                self.is_results_loading = true;
                self.loading_skeleton_visible = shows_skeleton;
                self.error_kind = None;
            }
            Event::SearchCleared => {
                self.view = View::Default;
                self.show_front(Str::default());
                self.result_status = ResultStatus::Idle;
            }
            Event::SearchRequested { request, term, shows_skeleton } => {
                self.view = View::Default;
                self.is_results_loading = true;
                self.loading_skeleton_visible = shows_skeleton;
                self.active_result_request = Some((request, Asked::Search(term)));
                self.error_kind = None;
            }
            Event::Succeeded { request, asked, count } => {
                let is_active = self.is_active(request, &asked);
                self.view = if asked == Asked::Trending { View::Trending } else { View::Default };
                if is_active {
                    self.show_results(&asked, count);
                }
            }
            Event::Failed { request, asked } => {
                if asked != Asked::Trending {
                    self.view = View::Default;
                }
                if self.is_active(request, &asked) {
                    self.leave_results();
                    if self.result_count == 0 {
                        self.result_status = ResultStatus::Error;
                    }
                    self.error_kind = Some(ErrorKind::Results);
                }
            }
            Event::SuggestRequested { request, term } => self.active_suggest_request = Some((request, term)),
            Event::SuggestEnded { request, term } => {
                if self.active_suggest_request == Some((request, term)) {
                    self.active_suggest_request = None;
                }
            }
            Event::LoadingSkeletonElapsed { request, asked } => {
                if self.active_result_request == Some((request, asked)) {
                    self.loading_skeleton_visible = true;
                }
            }
        }
    }

    // ---- what the window shows ----

    pub fn view(&self) -> View {
        self.view
    }
    pub fn search_term(&self) -> &Str {
        &self.search_term
    }
    pub fn is_loading(&self) -> bool {
        self.is_featured_loading || self.is_results_loading
    }
    pub fn should_show_loading_skeleton(&self) -> bool {
        self.is_results_loading && self.loading_skeleton_visible
    }
    /// Nothing can be shown until the front page has come.
    pub fn is_waiting_for_landing_page(&self) -> bool {
        self.is_featured_loading
            && self.is_showing_featured()
            && !self.has_featured_content
            && self.search_term.trim().is_empty()
    }
    pub fn is_showing_featured(&self) -> bool {
        self.view == View::Default && self.surface == Surface::Featured
    }
    pub fn is_showing_favorites(&self) -> bool {
        self.view == View::Favorites && self.surface == Surface::Favorites
    }
    pub fn is_showing_results(&self) -> bool {
        self.surface == Surface::Results && self.view != View::Favorites
    }
    pub fn is_showing_search_results(&self) -> bool {
        self.is_showing_results() && self.result_is_search
    }
    pub fn should_render_search_results(&self) -> bool {
        self.is_showing_results() || self.is_results_loading
    }
    pub fn should_show_no_results(&self) -> bool {
        !self.is_results_loading
            && self.is_showing_results()
            && self.result_status == ResultStatus::Empty
            && (self.view == View::Trending || !self.search_term.trim().is_empty())
    }
    pub fn should_show_error(&self) -> bool {
        let front_is_there = self.is_showing_featured() && self.has_featured_content;
        !self.is_loading()
            && match self.error_kind {
                None => false,
                Some(ErrorKind::Featured) => self.is_showing_featured() && !self.has_featured_content,
                Some(ErrorKind::Results) => {
                    !front_is_there && self.result_status == ResultStatus::Error && self.result_count == 0
                }
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(events: Vec<Event>) -> Machine {
        let mut machine = Machine::default();
        events.into_iter().for_each(|event| machine.apply(event));
        machine
    }
    fn cats() -> Asked {
        Asked::Search("cats".into())
    }
    fn typed(term: &'static str) -> Event {
        Event::SearchTermChanged { term: term.into(), shows_skeleton: true }
    }
    fn searched(request: u32) -> Event {
        Event::SearchRequested { request, term: "cats".into(), shows_skeleton: true }
    }

    #[test]
    fn front_page() {
        let asked = Event::FeaturedRequested { request: 1, has_content: false };
        assert!(after(vec![asked.clone()]).is_waiting_for_landing_page());
        let old = after(vec![asked.clone(), Event::FeaturedSucceeded { request: 7, has_content: true }]);
        assert!(old.is_waiting_for_landing_page());
        assert!(after(vec![asked, Event::FeaturedFailed { request: 1 }]).should_show_error());
    }

    #[test]
    fn searching() {
        let machine = after(vec![typed(" cats "), searched(1)]);
        assert!(machine.should_show_loading_skeleton() && machine.is_active(1, &cats()));
        let found = |count| Event::Succeeded { request: 1, asked: cats(), count };
        let machine = after(vec![typed("cats"), searched(1), found(3)]);
        assert!(machine.is_showing_search_results() && !machine.is_loading());
        assert!(after(vec![typed("cats"), searched(1), found(0)]).should_show_no_results());
        let late = after(vec![typed("cats"), searched(1), searched(2), found(3)]);
        assert!(late.is_loading() && !late.is_showing_results());
        let failed = Event::Failed { request: 1, asked: cats() };
        assert!(after(vec![typed("cats"), searched(1), failed]).should_show_error());
        assert!(after(vec![typed("cats"), searched(1), found(3), Event::SearchCleared]).is_showing_featured());
    }

    #[test]
    fn pages() {
        let trending = Event::Succeeded { request: 1, asked: Asked::Trending, count: 2 };
        let machine = after(vec![Event::TrendingRequested { request: 1 }, trending.clone()]);
        assert_eq!(machine.view(), View::Trending);
        let machine = after(vec![Event::TrendingRequested { request: 1 }, Event::FavoritesOpened, trending]);
        assert!(machine.is_showing_favorites());
        assert_eq!(sanitize_search_term(&"å".repeat(120)).chars().count(), 100);
    }
}
