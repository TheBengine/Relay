// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/message_search_bar/useMessageSearchAutocomplete.ts

use super::suggestions::*;
use crate::rules::channel_search::SearchContext;
use crate::rules::search_dates::{format_day, format_minute, match_search_date_words};
use crate::rules::search_filter_options::*;
use crate::rules::search_history::{search_history, SEARCH_HISTORY_DISPLAY_LIMIT};
use crate::rules::search_privacy_utils::{build_segments_from_hints, format_entry_for_streamer_mode};
use crate::rules::search_query_parser::SearchHints;
use crate::rules::search_query_tokens::resolve_current_word;
use crate::rules::search_token_replacement::{replace_search_token_at_cursor, SearchTokenReplacement};
use crate::rules::search_utils::{SearchSegment, SegmentKind};
use base::{tr, Id, Str};
use editor::composer::composer_ime::{is_ime_composing, is_primary_modifier_pressed};
use editor::core::wide::Wide;
use editor::search::lexical_search_input::LexicalSearchInputHandle;
use editor::search::search_editor_model::SearchSelectionDirection;
use state::member::member_search::SearchContext as MemberSearchContext;
use state::member::member_search_worker::MemberSearchFilters;
use state::user::locale_utils::get_current_locale;
use state::user::nickname_utils::format_user_tag_for_streamer_mode;
use state::{component_bus, member_search, streamer_mode, users, Channel, User};
use std::rc::Rc;
use ui::utils::relative_day_labels::relative_day_label_capitalized;
use view::prelude::*;
use view::{spawn, Listen, Listener, Timer};

const MAX_MEMBER_SEARCH_RESULTS: usize = 25;
const MAX_DATE_WORD_SUGGESTIONS: usize = 10;

/// The state of the field and its suggestions.
#[derive(Clone)]
pub struct SearchAutocomplete {
    channel: Rc<Channel>,
    context_id: Id,
    context: Rc<SearchContext>,
    value: Wide,
    filters: Rc<Vec<SearchFilterOption>>,
    allowed: SearchFilterEligibility,
    pub is_focused: State<bool>,
    pub kind: State<Option<AutocompleteType>>,
    selected: State<i32>,
    hovered: State<i32>,
    has_navigated: State<bool>,
    has_interacted: State<bool>,
    current_filter: State<Option<SearchFilterOption>>,
    pub suppress_auto_open: State<bool>,
    pub input: Ref<Option<LexicalSearchInputHandle>>,
    hints: Ref<SearchHints>,
    pub options: Rc<Vec<Suggestion>>,
    /// How many filters stand before the history.
    pub history_filters: usize,
}

fn later(ms: f64, run: impl FnOnce() + 'static) {
    spawn(async move {
        host::timers::sleep(ms).await;
        run();
    });
}

pub fn use_message_search_autocomplete(channel: Rc<Channel>, context_id: Id, context: Rc<SearchContext>) -> SearchAutocomplete {
    let value = context.query.get();
    let filters = use_memo((), || Rc::new(get_search_filter_options()));
    let allowed = SearchFilterEligibility {
        is_in_guild_channel: channel.guild_id.is_some(),
        hide_personal_information: streamer_mode().should_hide_personal_information(),
    };
    let found_members = use_state(Vec::<Rc<User>>::new);
    let mut this = SearchAutocomplete {
        channel,
        context_id,
        context,
        value,
        filters,
        allowed,
        is_focused: use_state(|| false),
        kind: use_state(|| None),
        selected: use_state(|| -1),
        hovered: use_state(|| -1),
        has_navigated: use_state(|| false),
        has_interacted: use_state(|| false),
        current_filter: use_state(|| None),
        suppress_auto_open: use_state(|| false),
        input: use_ref(|| None),
        hints: use_ref(SearchHints::default),
        options: Rc::default(),
        history_filters: 0,
    };
    let newest = use_ref(|| None::<SearchAutocomplete>);
    use_effect((), move || {
        let open = move || {
            if let Some(this) = newest.get() {
                this.open_search_input();
            }
        };
        let find = Listener::with(&dom::document(), "keydown", Listen::CAPTURE, move |event: web::KeyboardEvent| {
            if event.key().eq_ignore_ascii_case("f") && is_primary_modifier_pressed(&event) {
                event.prevent_default();
                event.stop_propagation();
                open();
            }
        });
        (find, component_bus::MESSAGE_SEARCH_OPEN.subscribe(move |()| open()))
    });
    use_member_search(&this, found_members);
    this.options = Rc::new(this.resolve_options(found_members));
    if this.kind.get() == Some(AutocompleteType::History) {
        this.history_filters = this.options.iter().take_while(|one| matches!(one, Suggestion::Filter(_))).count();
    }
    newest.set(Some(this.clone()));

    let deps = (this.value.clone(), this.is_focused.get(), this.suppress_auto_open.get(), allowed);
    use_effect(deps, with!((this) move || this.choose_kind()));
    let (selected, total) = (this.selected.get(), this.options.len() as i32);
    use_effect((selected, total), with!((this) move || {
        if total > 0 && (selected >= total || selected < -1) {
            this.selected.set(-1);
        }
    }));
    this
}

fn use_member_search(this: &SearchAutocomplete, found: State<Vec<Rc<User>>>) {
    let this = this.clone();
    let search = use_ref(|| None::<MemberSearchContext>);
    use_effect((), move || {
        let context = member_search().get_search_context(
            move |results| found.set(results.iter().filter_map(|result| users().get_user(result.id)).collect()),
            MAX_MEMBER_SEARCH_RESULTS,
        );
        search.set(Some(context.clone()));
        Cleanup::new(move || {
            context.destroy();
            search.set(None);
        })
    });
    let kind = this.kind.get();
    let filter = this.current_filter.get();
    let is_user_filter = kind == Some(AutocompleteType::Users)
        && filter.as_ref().is_some_and(|filter| matches!(filter.key.trim_start_matches('-'), "from" | "mentions"));
    let plan = get_user_guild_search_plan(this.context.scope.get(), this.channel.guild_id);
    let deps = (kind, filter.clone(), this.value.clone(), plan, this.channel.id);
    use_effect(deps, with!((this) move || {
        let search = search.get()?;
        let word = this.current_word().text();
        let query = match kind {
            _ if plan == GuildSearchPlan::None => "",
            Some(AutocompleteType::Plaintext) => word.trim(),
            _ if is_user_filter => word.get(filter.map_or(0, |filter| filter.syntax.len())..).unwrap_or_default().trim(),
            _ => "",
        };
        if query.is_empty() {
            search.cancel_search();
            found.set(Vec::new());
            return None;
        }
        let guild = if let GuildSearchPlan::Guild(id) = plan { Some(id) } else { None };
        let boosters = build_user_search_boosters(&this.channel, plan);
        let nobody = Default::default;
        search.begin_search(query, MemberSearchFilters { friends: false, guild }, nobody(), nobody(), boosters);
        let guilds = guilds_to_search(plan);
        if !is_user_filter || guilds.is_empty() {
            return None;
        }
        let (query, first) = (query.to_owned(), this.channel.guild_id);
        Some(Timer::after(300, move || {
            spawn(async move { member_search().fetch_members_in_background(&query, &guilds, first).await });
        }))
    }));
}

impl SearchAutocomplete {
    fn cursor(&self) -> i32 {
        self.input.get().map_or(self.value.len(), |input| input.selection().start)
    }
    fn current_word(&self) -> Wide {
        resolve_current_word(&self.value, self.cursor())
    }
    fn segments(&self) -> Rc<Vec<SearchSegment>> {
        self.context.segments.get_untracked()
    }

    /// What stands behind the filter that is written.
    fn term(&self, word: &str) -> Option<(SearchFilterOption, String)> {
        let filter = self.current_filter.get()?;
        let term = word.get(filter.syntax.len()..).unwrap_or_default().to_owned();
        Some((filter, term))
    }

    fn suggest_people(&self, found: State<Vec<Rc<User>>>, term: &str, limit: usize) -> Vec<Rc<User>> {
        match get_user_guild_search_plan(self.context.scope.get(), self.channel.guild_id) {
            GuildSearchPlan::None => suggest_people_here(&self.channel, term, limit),
            _ => found.get().into_iter().take(limit).collect(),
        }
    }

    fn resolve_options(&self, found: State<Vec<Rc<User>>>) -> Vec<Suggestion> {
        let Some(kind) = self.kind.get() else { return Vec::new() };
        let word = self.current_word().text();
        let scope = self.context.scope.get();
        match kind {
            AutocompleteType::Filters => {
                suggest_filters(&self.filters, self.allowed, &word).into_iter().map(Suggestion::Filter).collect()
            }
            AutocompleteType::History => {
                let filters = build_history_filter_rows(&self.filters, self.allowed).into_iter().map(Suggestion::Filter);
                let entries = search_history().search(&word, Some(self.context_id));
                filters.chain(entries.into_iter().take(SEARCH_HISTORY_DISPLAY_LIMIT).map(Suggestion::History)).collect()
            }
            AutocompleteType::Plaintext => self.plaintext_rows(found, word.trim()),
            _ => {
                let Some((filter, term)) = self.term(&word) else { return Vec::new() };
                match kind {
                    AutocompleteType::Users => {
                        let people = self.suggest_people(found, &term, MAX_FILTER_VALUE_SUGGESTIONS);
                        people.into_iter().map(Suggestion::User).collect()
                    }
                    AutocompleteType::Channels => {
                        let found = suggest_channels(&self.channel, scope, &term, MAX_FILTER_VALUE_SUGGESTIONS);
                        found.into_iter().map(Suggestion::Channel).collect()
                    }
                    AutocompleteType::Values => suggest_values(&filter, &term).into_iter().map(Suggestion::Value).collect(),
                    _ => suggest_dates(term.trim()),
                }
            }
        }
    }

    fn plaintext_rows(&self, found: State<Vec<Rc<User>>>, term: &str) -> Vec<Suggestion> {
        const LIMIT: usize = PLAINTEXT_SUGGESTIONS_PER_FILTER;
        if term.is_empty() {
            return Vec::new();
        }
        let mut rows = Vec::new();
        for key in PLAINTEXT_SUGGESTION_FILTER_KEYS {
            if !self.filters.iter().any(|filter| filter.key == key && self.allowed.allows(filter)) {
                continue;
            }
            if key == "in" {
                let channels = suggest_channels(&self.channel, self.context.scope.get(), term, LIMIT);
                rows.extend(channels.into_iter().map(|channel| Suggestion::ChannelFor(key, channel)));
            } else {
                rows.extend(self.suggest_people(found, term, LIMIT).into_iter().map(|user| Suggestion::UserFor(key, user)));
            }
        }
        if rows.is_empty() {
            rows.extend(order_inline_filter_options(&self.filters, self.allowed).into_iter().map(Suggestion::Filter));
        }
        rows
    }

    /// Which suggestions belong to what is written.
    fn choose_kind(&self) {
        if !self.is_focused.get() || self.suppress_auto_open.get() {
            self.close();
            self.selected.set(-1);
            self.hovered.set(-1);
            self.has_navigated.set(false);
            self.has_interacted.set(false);
            return;
        }
        let word = self.current_word().text();
        if let Some(filter) = self.filters.iter().find(|filter| word.starts_with(filter.syntax)) {
            if !self.allowed.allows(filter) {
                self.close();
                return;
            }
            if let Some(kind) = kind_of_filter(filter) {
                self.kind.set(Some(kind));
                self.current_filter.set(Some(filter.clone()));
                self.selected.set(0);
                self.has_navigated.set(false);
            } else {
                self.close();
            }
            return;
        }
        let is_part = |filter: &SearchFilterOption| filter.syntax.contains(&word) || filter.key.contains(&word);
        self.current_filter.set(None);
        self.kind.set(Some(match () {
            _ if word.is_empty() => AutocompleteType::History,
            _ if self.filters.iter().any(is_part) => AutocompleteType::Filters,
            _ => AutocompleteType::Plaintext,
        }));
    }

    fn close(&self) {
        self.kind.set(None);
        self.current_filter.set(None);
    }

    /// Closed until something is written.
    fn close_for_now(&self) {
        self.close();
        self.has_navigated.set(false);
        self.suppress_auto_open.set(true);
    }

    pub fn keyboard_focus_index(&self) -> i32 {
        let is_shown = self.has_navigated.get() || self.kind.get().is_some_and(AutocompleteType::is_value);
        if is_shown { self.selected.get() } else { -1 }
    }
    pub fn hover_index(&self) -> i32 {
        if self.has_interacted.get() { self.hovered.get() } else { -1 }
    }
    pub fn hover(&self, index: Option<usize>) {
        self.hovered.set(index.map_or(-1, |index| index as i32));
        if index.is_some() {
            self.has_interacted.set(true);
        }
    }
    pub fn reset_selected_index(&self) {
        self.selected.set(-1);
    }

    fn focus_at(&self, cursor: i32) {
        if let Some(input) = self.input.get() {
            input.focus();
            input.set_selection_range(cursor, cursor, SearchSelectionDirection::None);
        }
    }

    fn submit(&self) {
        let context = &self.context;
        let (query, segments) = (context.query.get_untracked(), context.segments.get_untracked());
        context.submit(query, segments, self.context_id, self.channel.guild_id);
    }
    fn submit_later(&self) {
        let this = self.clone();
        later(0.0, move || this.submit());
    }
    fn remember(&self, query: &Wide) {
        search_history().add(&query.text(), Some(self.context_id), Some(self.hints.get()));
    }

    /// Ctrl+F: the field, narrowed to the channel one is in.
    fn open_search_input(&self) {
        let Some(input) = self.input.get() else { return };
        let end = input.value().len();
        let Some(name) = self.channel.name.clone().filter(|name| self.channel.guild_id.is_some() && !name.is_empty()) else {
            self.focus_at(end);
            return;
        };
        let segments = self.segments();
        let display = if name.contains(char::is_whitespace) { format!("in:\"{name}\"") } else { format!("in:{name}") };
        let display = Wide::from(display);
        let existing = segments.iter().find(|one| one.kind == SegmentKind::Channel && one.filter_key.as_str() == "in");
        if existing.is_some_and(|one| one.id == self.channel.id) {
            self.focus_at(end);
            return;
        }
        let (start, old_end) = existing.map_or((0, 0), |one| (one.start, one.end));
        let written = if existing.is_some() { display.clone() } else { display.concat(&" ".into()) };
        let delta = written.len() - (old_end - start);
        let moved = |one: &SearchSegment| {
            let by = if one.start >= old_end { delta } else { 0 };
            SearchSegment { start: one.start + by, end: one.end + by, ..one.clone() }
        };
        let mut next: Vec<SearchSegment> = segments.iter().filter(|one| Some(*one) != existing).map(moved).collect();
        next.push(SearchSegment {
            kind: SegmentKind::Channel,
            filter_key: "in".into(),
            id: self.channel.id,
            start,
            end: start + display.len(),
            display_text: display,
        });
        self.hints.update(|hints| {
            hints.channels_by_name.insert(name.to_string(), self.channel.id);
        });
        let value = self.value.splice(start, old_end - start, &written);
        let cursor = value.len();
        self.context.set_input(value, next);
        self.suppress_auto_open.set(true);
        self.focus_at(cursor);
    }

    fn replace_token(&self, syntax: &str, value: &str, add_space: bool, segment: Option<(SegmentKind, &'static str, Id)>) {
        let done = replace_search_token_at_cursor(&self.value, self.cursor(), &self.segments(), syntax, value, add_space, segment);
        let SearchTokenReplacement { text, cursor, segments } = done;
        self.context.set_input(text.clone(), segments);
        self.focus_at(cursor);
        self.selected.set(-1);
        self.close();
        // A filter alone still waits for its value.
        if add_space && !text.trim().is_empty() {
            self.remember(&text);
            self.suppress_auto_open.set(true);
            self.submit_later();
        }
    }

    fn select_user(&self, key: &'static str, syntax: &str, user: &User) {
        let tag = format_user_tag_for_streamer_mode(user);
        self.hints.update(|hints| {
            hints.users_by_tag.insert(tag.to_string(), user.id);
        });
        self.replace_token(syntax, &tag, true, Some((SegmentKind::User, key, user.id)));
    }

    fn select_channel(&self, key: &'static str, syntax: &str, channel: &Channel) {
        let name = Some(resolve_channel_suggestion_display_name(channel)).filter(|name| !name.is_empty());
        let name = name.unwrap_or_else(|| tr!("Unnamed"));
        self.hints.update(|hints| {
            hints.channels_by_name.insert(name.to_string(), channel.id);
        });
        self.replace_token(syntax, &name, true, Some((SegmentKind::Channel, key, channel.id)));
    }

    pub fn select(&self, index: usize) {
        let Some(option) = self.options.get(index) else { return };
        let filter = self.current_filter.get();
        let syntax_of = |key: &str| self.filters.iter().find(|filter| filter.key == key).map_or("", |filter| filter.syntax);
        match (option, filter) {
            (Suggestion::Filter(filter), _) => {
                let is_history = self.kind.get() == Some(AutocompleteType::History);
                self.replace_token(filter.syntax, "", false, None);
                if is_history {
                    self.current_filter.set(Some(filter.clone()));
                    self.kind.set(kind_of_filter(filter).or(Some(AutocompleteType::Values)));
                    self.has_navigated.set(false);
                }
            }
            (Suggestion::User(user), Some(filter)) => self.select_user(filter.key, filter.syntax, user),
            (Suggestion::Channel(channel), Some(filter)) => self.select_channel(filter.key, filter.syntax, channel),
            (Suggestion::Value(option), Some(filter)) => self.replace_token(filter.syntax, option.value, true, None),
            (Suggestion::Date { value, .. }, Some(filter)) => self.replace_token(filter.syntax, value, true, None),
            (Suggestion::UserFor(key, user), _) => self.select_user(key, syntax_of(key), user),
            (Suggestion::ChannelFor(key, channel), _) => self.select_channel(key, syntax_of(key), channel),
            (Suggestion::History(entry), _) => {
                let entry = format_entry_for_streamer_mode(entry);
                let query = Wide::from(entry.query.as_str());
                self.context.set_input(query.clone(), build_segments_from_hints(&query, entry.hints.as_ref()));
                search_history().add(&entry.query, Some(self.context_id), entry.hints);
                self.focus_at(query.len());
                self.selected.set(-1);
                self.close();
                self.suppress_auto_open.set(true);
                self.submit_later();
            }
            _ => {}
        }
    }

    pub fn handle_key_down(&self, event: &KeyboardEvent) {
        if is_ime_composing(event.native()) {
            return;
        }
        let (key, kind, total) = (event.key(), self.kind.get(), self.options.len() as i32);
        let has_navigated = self.has_navigated.get();
        match key.as_str() {
            "?" if kind.is_none() => event.prevent_default(),
            "Enter" => {
                event.prevent_default();
                let chooses = kind.is_some_and(|kind| has_navigated || kind.is_value()) && total > 0;
                if !chooses {
                    self.remember(&self.value);
                    self.close_for_now();
                    self.submit();
                } else if let Ok(index) = usize::try_from(self.selected.get()) {
                    self.select(index);
                }
            }
            "Escape" => {
                event.prevent_default();
                if kind.is_some() && total > 0 {
                    self.selected.set(-1);
                    self.close_for_now();
                } else if !self.value.is_empty() {
                    self.context.set_input(Wide::default(), Vec::new());
                    self.selected.set(-1);
                    self.close_for_now();
                } else if self.context.is_active.get() {
                    self.close();
                    self.context.close();
                } else {
                    self.close();
                    if let Some(input) = self.input.get() {
                        input.blur();
                    }
                }
            }
            "ArrowDown" | "ArrowUp" if kind.is_some() && total > 0 => {
                event.prevent_default();
                let before = self.selected.get();
                let next = match key.as_str() {
                    "ArrowDown" => before + 1,
                    _ if before == -1 => total - 1,
                    _ => before - 1 + total,
                };
                self.selected.set(next % total);
                self.has_navigated.set(true);
            }
            "Tab" if kind.is_some() && total > 0 => {
                self.close();
                self.has_navigated.set(false);
            }
            _ => {}
        }
    }

    pub fn handle_input_value_change(&self, value: Wide) {
        self.context.set_input(value, Vec::new());
        self.has_navigated.set(false);
        self.suppress_auto_open.set(false);
        self.has_interacted.set(false);
    }

    pub fn handle_history_clear(&self) {
        search_history().clear(Some(self.context_id));
        self.kind.set(Some(AutocompleteType::History));
        self.selected.set(-1);
    }
}

fn kind_of_filter(filter: &SearchFilterOption) -> Option<AutocompleteType> {
    Some(match filter.key.trim_start_matches('-') {
        "before" | "after" | "during" | "on" => AutocompleteType::Date,
        "from" | "mentions" => AutocompleteType::Users,
        "in" => AutocompleteType::Channels,
        _ if !filter.values.is_empty() => AutocompleteType::Values,
        _ => return None,
    })
}

fn suggest_dates(term: &str) -> Vec<Suggestion> {
    let now = base::time::now();
    if !term.is_empty() {
        let words = match_search_date_words(term, MAX_DATE_WORD_SUGGESTIONS, now);
        return words.into_iter().map(Str::from).map(|word| Suggestion::Date { label: word.clone(), value: word }).collect();
    }
    let locale = get_current_locale();
    let day = |offset| Suggestion::Date {
        label: relative_day_label_capitalized(&locale, offset).into(),
        value: format_day(now, offset).into(),
    };
    let moment = Suggestion::Date {
        label: base::time::relative(0.0, "second", &locale, r#"{"numeric":"auto"}"#).into(),
        value: format_minute(now).into(),
    };
    vec![day(0), day(-1), moment]
}
