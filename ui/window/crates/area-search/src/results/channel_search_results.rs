// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/channel/components/ChannelSearchResults.tsx, SearchResultGrouping.ts

use super::highlight::highlight;
use super::message_context_prefix::MessageContextPrefix;
use super::open_result::{jump_to, open_channel, should_row_jump};
use super::run_search::{
    apply_mature_content, apply_sort_mode, get_adaptive_visible_page_count, get_search_page_count, get_sort_mode_options,
    run_channel_search, sort_icon, RESULTS_PER_PAGE,
};
use super::views::{empty_state, error_state, indexing_state, results_header, unapplied_query_state};
use crate::bar::message_search_bar::open_scope_menu;
use crate::rules::channel_search::{
    channel_search, get_channel_search_context_id, Search, SearchContext, SearchState, SortMode,
};
use crate::rules::search_scope_options::{get_scope_options, resolve_search_scope};
use crate::rules::search_utils::{parse_with_segments, FoundMessages, MessageSearchParams, Scope};
use base::{tr, Id};
use css::ChannelSearchResults as styles;
use icons::{Icon, Weight};
use shared::messaging::use_message_list_keyboard_navigation::{
    use_message_list_keyboard_navigation, MessageListKeyboardNavigation,
};
use shared::messaging::use_message_selection_copy::message_selection_copy_of;
use shared::messaging::use_near_viewport::NEAR_VIEWPORT_SURFACE;
use state::{channels, slots, Channel, Message};
use std::rc::Rc;
use ui::action_menu::{MenuGroup, MenuItemRadio};
use ui::commands::context_menu_commands;
use ui::components::pagination::Pagination;
use ui_base::accessibility::register_jump_section_focus_handler;
use ui_base::focus_ring::{FocusRing, Offset};
use ui_base::scroller::{use_scroller, Glide, Scroller, ScrollerHandle};
use view::prelude::*;
use view::web::{Element, FocusOptions, ScrollIntoViewOptions, ScrollLogicalPosition};

const MESSAGE_SELECTOR: &str = "[role=\"article\"][data-channel-id][data-message-id]";

/// `getChannelSearchIndexingPollInterval`
fn poll_interval(polls: u32) -> i32 {
    (1500.0 * 1.25_f64.powi(polls.min(20) as i32)).min(5000.0).round() as i32
}

/// Asks the server for this panel.
#[derive(Clone)]
struct Searcher {
    channel: Rc<Channel>,
    context: Rc<SearchContext>,
    context_id: Id,
    sort_mode: State<SortMode>,
    scroller: ScrollerHandle,
    /// What was asked last, answered or not.
    attempt: Ref<Option<Search>>,
    asked: Ref<u32>,
}

impl Searcher {
    fn params(&self, page: u32, sort_mode: SortMode, wanted: Option<Scope>) -> MessageSearchParams {
        let (query, segments) = (self.context.active_query.get_untracked(), self.context.active_segments.get_untracked());
        let mut params = parse_with_segments(&query, &segments, Some(self.context_id), self.channel.guild_id);
        params.page = Some(page);
        params.hits_per_page = Some(RESULTS_PER_PAGE);
        let options = get_scope_options(Some(&self.channel));
        let scope = resolve_search_scope(self.context.scope.get_untracked(), params.scope, wanted, &options);
        self.context.scope.set(scope);
        params.scope = Some(scope);
        apply_sort_mode(&mut params, sort_mode);
        apply_mature_content(&mut params, self.channel.id);
        params
    }

    fn scroll_to_top(&self) {
        self.context.scroll_position.set(0.0);
        self.scroller.scroll_to(0.0, Glide::JUMP);
    }

    /// A later question makes the answer of an earlier one worth nothing.
    fn ask(&self, params: MessageSearchParams, search: Search, polls: Option<u32>) {
        let ticket = self.asked.get().wrapping_add(1);
        self.asked.set(ticket);
        let Searcher { context, asked, .. } = self.clone();
        let (channel_id, guild_id) = (self.channel.id, self.channel.guild_id);
        view::spawn(async move {
            let mut answer = run_channel_search(channel_id, guild_id, params).await;
            if asked.get() != ticket {
                return;
            }
            if let (SearchState::Indexing(count), Some(polls)) = (&mut answer, polls) {
                *count = polls + 1;
            }
            rx::batch(|| {
                if matches!(answer, SearchState::Success(_)) {
                    context.last.set(Some(search));
                }
                context.state.set(answer);
            });
        });
    }

    fn search(&self, scope: Scope, sort_mode: SortMode) -> Search {
        Search {
            query: self.context.active_query.get_untracked(),
            segments: self.context.active_segments.get_untracked(),
            refresh_key: self.context.refresh_key.get_untracked(),
            scope,
            sort_mode,
        }
    }

    fn perform(&self, page: u32, sort_mode: Option<SortMode>, scope: Option<Scope>) {
        if self.context.active_query.get_untracked().trim().is_empty() {
            return;
        }
        rx::untracked(|| rx::batch(|| {
            let sort_mode = sort_mode.unwrap_or_else(|| self.sort_mode.get());
            let params = self.params(page, sort_mode, scope);
            let search = self.search(params.scope.unwrap_or_default(), sort_mode);
            self.attempt.set(Some(search.clone()));
            self.context.state.set(SearchState::Loading);
            self.scroll_to_top();
            self.ask(params, search, None);
        }));
    }

    fn poll(&self, polls: u32) {
        rx::untracked(|| rx::batch(|| {
            let sort_mode = self.sort_mode.get();
            let params = self.params(1, sort_mode, None);
            let search = self.search(params.scope.unwrap_or_default(), sort_mode);
            self.ask(params, search, Some(polls));
        }));
    }
}

/// Messages that follow each other and stand in the same channel.
fn build_result_groups(messages: &[Rc<Message>]) -> Vec<(Id, Rc<Vec<Rc<Message>>>)> {
    let groups = messages.chunk_by(|a, b| a.channel_id == b.channel_id);
    groups.filter_map(|group| Some((group.first()?.channel_id, Rc::new(group.to_vec())))).collect()
}

fn row(channel: Rc<Channel>, message: Rc<Message>, index: Option<usize>, is_group_start: bool, children: Node) -> Node {
    let on_click = with!((channel, message) move |event: MouseEvent| {
        if should_row_jump(&event) {
            jump_to(channel.clone(), &message);
        } else {
            event.stop_propagation();
        }
    });
    let on_key_down = with!((channel, message) move |event: KeyboardEvent| {
        let is_plain = !(event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key());
        if event.key() != "Enter" || event.native().default_prevented() || !is_plain {
            return;
        }
        if event.target_element().is_some_and(|target| target.matches(MESSAGE_SELECTOR).unwrap_or(false)) {
            event.prevent_default();
            jump_to(channel.clone(), &message);
        }
    });
    let part = if index.is_some() { "render-message-wrapper" } else { "render-content" };
    jsx! {
        <div className={styles::messageItem} data-message-index={index.map(|index| index.to_string())}
            data-message-id={message.id.to_string()} data-is-group-start={is_group_start.to_string()}
            onClick={on_click} onKeyDown={on_key_down} role="none"
            data-flx={format!("channel.channel-search-results.{part}.message-item")}>
            {children}
        </div>
    }
}

fn jump_button(channel: Rc<Channel>, message: Rc<Message>) -> Node {
    let on_click = move || jump_to(channel.clone(), &message);
    jsx! {
        <FocusRing offset={Offset::all(-2.0)} ringClassName={styles::focusRingTight}>
            <button type="button" className={styles::jumpButton} onClick={on_click}
                data-flx="channel.channel-search-results.render-message-actions.jump-button">
                {tr!("Jump")}
            </button>
        </FocusRing>
    }
}

/// Found messages with where they stand above them.
#[component]
fn ResultGroup(channel: Rc<Channel>, messages: Rc<Vec<Rc<Message>>>, scope: Scope, on_close: Callback) -> Node {
    let show_guild_meta = matches!(scope, Scope::AllGuilds | Scope::All | Scope::OpenDmsAndAllGuilds);
    let draw = with!((channel) move |(message, shown): (Rc<Message>, Node)| {
        let actions = jump_button(channel.clone(), message.clone());
        let children = jsx! {
            <>
                {shown}
                <div className={styles::actionButtons} data-flx="channel.channel-search-results.render-content.action-buttons">
                    {actions}
                </div>
            </>
        };
        row(channel.clone(), message, None, true, children)
    });
    let wrap = with!((channel) move |(message, index, is_first, children): (Rc<Message>, usize, bool, Node)| {
        row(channel.clone(), message, Some(index), is_first, children)
    });
    let draw = use_callback(channel.clone(), draw);
    let wrap = use_callback(channel.clone(), wrap);
    let actions = use_callback(channel.clone(), with!((channel) move |message| jump_button(channel.clone(), message)));
    let on_click = with!((channel) move || {
        let on_close = on_close.clone();
        open_channel(channel.clone(), move || on_close.run());
    });
    jsx! {
        <>
            <MessageContextPrefix channel={&channel} showGuildMeta={show_guild_meta} onClick={on_click} />
            {slots::SEARCH_RESULT_MESSAGES.call(slots::SearchResultMessages {
                channel,
                messages,
                draw: Some(draw),
                wrap: Some(wrap),
                actions: Some(actions),
                group_class_name: Some(styles::collapsedMessageGroup.into()),
                actions_class_name: Some(styles::actionButtons.into()),
            })}
        </>
    }
}

/// F6 and its like come back to the message that had the focus last.
fn keep_last_focused(list: HtmlElement) -> impl FnOnce() + 'static {
    let last = Rc::new(std::cell::RefCell::new(None::<HtmlElement>));
    let listener = Listener::new(&list, "focusin", with!((last) move |event: web::FocusEvent| {
        let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
        let message = target.and_then(|target| target.closest(MESSAGE_SELECTOR).ok()?);
        if let Some(message) = message {
            last.replace(message.dyn_into().ok());
        }
    }));
    let unregister = register_jump_section_focus_handler(&list, with!((list) move || {
        let known = last.borrow().clone().filter(|element| element.is_connected() && list.contains(Some(element)));
        let first = || list.query_selector(MESSAGE_SELECTOR).ok()??.dyn_into::<HtmlElement>().ok();
        let Some(target) = known.or_else(first) else { return false };
        let focus = FocusOptions::new();
        focus.set_prevent_scroll(true);
        let _ = target.focus_with_options(&focus);
        let reveal = ScrollIntoViewOptions::new();
        reveal.set_block(ScrollLogicalPosition::Nearest);
        reveal.set_inline(ScrollLogicalPosition::Nearest);
        target.scroll_into_view_with_scroll_into_view_options(&reveal);
        dom::document().active_element().is_some_and(|active| active == *target)
    }));
    move || {
        drop(listener);
        unregister();
    }
}

fn open_sort_menu(event: &MouseEvent, active: SortMode, choose: impl Fn(SortMode) + Clone + 'static) {
    context_menu_commands::open_from_element_bottom_right(event, move |_| {
        let items = get_sort_mode_options().into_iter().map(|(mode, label)| {
            let choose = choose.clone();
            jsx! {
                <MenuItemRadio key={format!("{mode:?}")} selected={mode == active} closeOnSelect onSelect={move || choose(mode)}
                    icon={jsx! { <Icon icon={sort_icon(mode)} size={16} weight={Weight::Bold} /> }}
                    data-flx="channel.channel-search-results.handle-sort-menu-open.menu-item-radio.sort-select">
                    {label}
                </MenuItemRadio>
            }
        });
        let items: Vec<Node> = items.collect();
        jsx! { <MenuGroup data-flx="channel.channel-search-results.handle-sort-menu-open.menu-group">{items}</MenuGroup> }
    }, Default::default());
}

#[component]
pub fn ChannelSearchResults(channel: Rc<Channel>) -> Node {
    let context_id = get_channel_search_context_id(&channel);
    let context = channel_search().get_context(context_id);
    let scroller = use_scroller();
    let list = use_state(|| None::<HtmlElement>);
    let visible_page_slots = use_state(get_adaptive_visible_page_count);
    let last = context.last.get();
    let last_sort_mode = last.as_ref().map(|last| last.sort_mode);
    let sort_mode = use_state(|| last_sort_mode.unwrap_or(SortMode::Newest));
    let searcher = Searcher {
        channel: channel.clone(),
        context: context.clone(),
        context_id,
        sort_mode,
        scroller,
        attempt: use_ref(|| None),
        asked: use_ref(|| 0),
    };
    use_message_list_keyboard_navigation(MessageListKeyboardNavigation {
        container: Some(scroller),
        allow_when_inactive: true,
        ..Default::default()
    });

    let found = context.state.get();
    let query = context.active_query.get();
    let segments = context.active_segments.get();
    let refresh_key = context.refresh_key.get();
    let scope = context.scope.get();
    let scope_options = get_scope_options(Some(&channel));
    let fallback = scope_options.first().map_or(Scope::Current, |(scope, _)| *scope);
    let scope_option = scope_options.iter().find(|(one, _)| *one == scope).or(scope_options.first()).cloned();
    let is_offered = scope_options.iter().any(|(one, _)| *one == scope);
    use_effect((is_offered, context_id), with!((context) move || {
        if !is_offered {
            context.scope.set(fallback);
        }
    }));
    use_effect((context_id, last_sort_mode), move || {
        if let Some(known) = last_sort_mode.filter(|known| *known != sort_mode.get()) {
            sort_mode.set(known);
        }
    });

    let status = std::mem::discriminant(&found);
    let is_success = matches!(found, SearchState::Success(_));
    let wanted = Search { query: query.clone(), segments, refresh_key, scope, sort_mode: sort_mode.get() };
    use_effect((context_id, wanted.clone(), last.clone(), status), with!((searcher) move || {
        if wanted.query.trim().is_empty() {
            searcher.attempt.set(None);
        } else if last.as_ref() == Some(&wanted) {
            let position = searcher.context.scroll_position.get();
            if is_success && position > 0.0 {
                searcher.scroller.scroll_to(position, Glide::JUMP);
            }
        } else if is_success || searcher.attempt.with(|attempt| attempt.as_ref() != Some(&wanted)) {
            searcher.perform(1, None, None);
        }
    }));
    let polls = if let SearchState::Indexing(polls) = found { Some(polls) } else { None };
    use_effect((channel.id, polls), with!((searcher) move || {
        polls.map(|polls| Timer::after(poll_interval(polls), move || searcher.poll(polls)))
    }));
    use_effect((), move || {
        Listener::new(&dom::window(), "resize", move |_: web::Event| visible_page_slots.set(get_adaptive_visible_page_count()))
    });
    let list_ref = use_callback((), move |node: Option<Element>| list.set(node.and_then(|node| node.dyn_into().ok())));
    use_effect(list.get(), move || list.get().map(|list| keep_last_focused(list)));
    let messages = if let SearchState::Success(found) = &found { found.messages.clone() } else { Rc::default() };
    use_layout_effect((is_success, query.clone(), messages.clone()), with!((query) move || {
        if !is_success || query.trim().is_empty() {
            return None;
        }
        scroller.viewport().and_then(|root| highlight(&root, &query))
    }));

    let choose_scope = with!((searcher) move |wanted: Scope| {
        if searcher.context.scope.get_untracked() != wanted {
            searcher.context.scope.set(wanted);
            searcher.perform(1, None, Some(wanted));
        }
    });
    let choose_sort_mode = with!((searcher) move |wanted: SortMode| {
        if sort_mode.get() != wanted {
            sort_mode.set(wanted);
            searcher.perform(1, Some(wanted), None);
        }
    });
    let on_close = use_callback(context_id, with!((context) move |()| context.close()));
    let unsearchable = context.unsearchable_query.get();
    let content = match &found {
        _ if !unsearchable.is_empty() => unapplied_query_state(&unsearchable),
        SearchState::Idle | SearchState::Loading => Node::Empty,
        SearchState::Indexing(_) => indexing_state(),
        SearchState::Error(error) => error_state(error, with!((searcher) move || searcher.perform(1, None, None))),
        SearchState::Success(found) if found.messages.is_empty() => empty_state(),
        SearchState::Success(FoundMessages { messages, channels: known, total, hits_per_page, page }) => {
            let (total_pages, capped) = get_search_page_count(*total, *hits_per_page);
            let groups = build_result_groups(messages).into_iter().filter_map(|(id, messages)| {
                let channel = known.iter().rfind(|channel| channel.id == id).cloned();
                let channel = channel.or_else(|| channels().get_channel(id))?;
                let key = format!("{id}-{}", messages.first()?.id);
                Some(jsx! { <ResultGroup key={key} channel={channel} messages={messages} scope={scope} onClose={&on_close} /> })
            });
            let groups: Vec<Node> = groups.collect();
            let on_scroll = with!((context) move |_| {
                context.scroll_position.set(scroller.viewport().map_or(0.0, |viewport| dom::scroll_top(&viewport)));
            });
            let surface = Callback::new(move |()| scroller.viewport().map(Element::from));
            let shown = jsx! {
                <Scroller key="channel-search-results-scroller-desktop" handle={scroller} className={styles::resultsScroller}
                    onScroll={on_scroll} fade={false} onCopy={message_selection_copy_of(messages)} data-message-selection-root="true"
                    data-flx="channel.channel-search-results.render-content.results-scroller">
                    <div ref={&list_ref} className={styles::resultsList}
                        data-flx="channel.channel-search-results.render-content.results-list">
                        {groups}
                    </div>
                    <div className={styles::resultsSpacer}
                        data-flx="channel.channel-search-results.render-content.results-spacer" />
                    <Pagination currentPage={*page} totalPages={total_pages} visiblePageSlots={visible_page_slots.get()}
                        onJumpToPage={with!((searcher) move |page| searcher.perform(page, None, None))} />
                    {(capped && *page == total_pages).then(|| jsx! {
                        <p className={styles::pageLimitNotice}
                            data-flx="channel.channel-search-results.render-content.page-limit-notice">
                            {tr!("Only the first {maxPages} pages of results can be shown. Try a more specific search.", maxPages = total_pages)}
                        </p>
                    })}
                </Scroller>
            };
            NEAR_VIEWPORT_SURFACE.provide(Some(surface), shown)
        }
    };
    let on_scope_menu_open = with!((channel) move |event: MouseEvent| {
        open_scope_menu(&event, &channel, scope, "channel.channel-search-results.handle-scope-menu-open", choose_scope.clone());
    });
    let on_sort_menu_open = move |event: MouseEvent| open_sort_menu(&event, sort_mode.get(), choose_sort_mode.clone());
    jsx! {
        <div className={styles::container} data-flx="channel.channel-search-results.container">
            {results_header(&found, scope_option.unwrap_or_default(), sort_mode.get(), on_scope_menu_open, on_sort_menu_open)}
            {content}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_less_often_with_time() {
        assert_eq!([0, 1, 2, 9].map(poll_interval), [1500, 1875, 2344, 5000]);
    }
}
