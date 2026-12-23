// SPDX-License-Identifier: AGPL-3.0-or-later
// From the lists of fluxer_app/src/features/threads/components/ThreadBrowser.tsx

use super::thread_menu::{open_thread_menu, report_thread_action_error};
use super::use_thread_search::{use_thread_search, ThreadSearchState};
use super::{prevent_shift_selection, thread_sign};
use base::{texts, tr, Id};
use css::ThreadBrowser as styles;
use state::slots;
use state::threads::channel_threads::last_activity_id;
use state::threads::thread_commands::{fetch_archived_threads, ArchivedThreadListKind};
use state::user::date_formatting::get_relative_date_string;
use state::{channel_threads, channels, thread_memberships, Channel};
use std::rc::Rc;
use ui::button::{Button, ButtonVariant};
use ui::components::spinner::{Spinner, SpinnerSize};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;

/// The thread, and whether Shift was held.
pub type OnOpen = Callback<(Rc<Channel>, bool)>;

#[component]
fn ThreadBrowserItem(thread: Rc<Channel>, on_open: OnOpen) -> Node {
    let open = with!((thread) move |event: MouseEvent| on_open.call((thread.clone(), event.shift_key())));
    let private_sign = thread.is_private_thread().then(|| slots::CHANNEL_ICON.call(slots::ChannelIcon {
        channel: Some(thread.id),
        kind: thread.kind,
        class_name: Str::default(),
        data_flx: "threads.thread-browser.thread-browser-item.private-icon".into(),
        size: Some("0.875rem".into()),
    }));
    jsx! {
        <FocusRing offset={-2.0} data-flx="threads.thread-browser.thread-browser-item.focus-ring">
            <button type="button" className={styles::item} onMouseDown={prevent_shift_selection} onClick={open}
                onContextMenu={with!((thread) move |event: MouseEvent| open_thread_menu(&event, &thread, Vec::new()))}
                data-flx="threads.thread-browser.thread-browser-item.item.open">
                <span className={styles::itemName} data-flx="threads.thread-browser.thread-browser-item.item-name">{thread.name.clone()}</span>
                <span className={styles::itemMeta} data-flx="threads.thread-browser.thread-browser-item.item-meta">
                    {private_sign}
                    {thread.has_message_count().then(|| jsx! {
                        <span data-flx="threads.thread-browser.thread-browser-item.message-count">
                            {tr!(texts::MESSAGE_COUNT, count = thread.message_count())}
                        </span>
                    })}
                    <span data-flx="threads.thread-browser.thread-browser-item.last-activity">
                        {get_relative_date_string(last_activity_id(&thread).timestamp())}
                    </span>
                </span>
            </button>
        </FocusRing>
    }
}

fn items(threads: Vec<Rc<Channel>>, on_open: &OnOpen) -> Vec<Node> {
    let item = |thread: Rc<Channel>| jsx! { <ThreadBrowserItem key={thread.id.to_string()} thread={&thread} onOpen={on_open} /> };
    threads.into_iter().map(item).collect()
}

fn empty_state(searching: bool) -> Node {
    let (title, hint) = if searching {
        (tr!("No threads match"), tr!("Try a different name or check the other tab."))
    } else {
        (tr!("There are no threads"), tr!("Stay focused on a conversation with a thread, a temporary text channel."))
    };
    jsx! {
        <div className={styles::empty} data-flx="threads.thread-browser.empty-state.empty">
            {thread_sign(styles::emptyIcon, "threads.thread-browser.empty-state.icon")}
            <span className={styles::emptyTitle} data-flx="threads.thread-browser.empty-state.title">{title}</span>
            <span data-flx="threads.thread-browser.empty-state.hint">{hint}</span>
        </div>
    }
}

#[component]
pub fn SearchResults(parent: Rc<Channel>, query: Str, archived: bool, on_open: OnOpen) -> Node {
    let (state, retry) = use_thread_search(parent.id, &query, archived);
    let is_shown = |thread: &Rc<Channel>| {
        thread.parent_id == Some(parent.id) && thread.is_archived() == archived && !(archived && thread.is_private_thread())
    };
    let shown = match state {
        ThreadSearchState::Idle | ThreadSearchState::Loading => jsx! {
            <div className={styles::loadMore} data-flx="threads.thread-browser.search-results.loading"><Spinner /></div>
        },
        ThreadSearchState::Indexing => jsx! {
            <div className={styles::notice} data-flx="threads.thread-browser.search-results.indexing">
                <Spinner size={SpinnerSize::Small} />
                <span data-flx="threads.thread-browser.search-results.indexing-text">{tr!(texts::SEARCH_INDEXING)}</span>
            </div>
        },
        ThreadSearchState::Failed => jsx! {
            <div className={styles::notice} role="alert" data-flx="threads.thread-browser.search-results.failed">
                <span data-flx="threads.thread-browser.search-results.failed-text">{tr!("Couldn't search threads. Try again later.")}</span>
                <Button small={true} fitContent={true} variant={ButtonVariant::Secondary} onClick={retry}
                    data-flx="threads.thread-browser.search-results.button.retry">
                    {tr!(texts::RETRY_SEARCH)}
                </Button>
            </div>
        },
        ThreadSearchState::Done(ids) => {
            let threads = ids.iter().filter_map(|id| channel_threads().get_thread(*id)).filter(is_shown).collect::<Vec<_>>();
            if threads.is_empty() { empty_state(true) } else { jsx! { <>{items(threads, &on_open)}</> } }
        }
    };
    jsx! { <div className={styles::list} role="status" data-flx="threads.thread-browser.search-results.list">{shown}</div> }
}

#[component]
pub fn ActiveThreads(parent: Rc<Channel>, on_open: OnOpen) -> Node {
    let mut threads = channel_threads().get_active_threads_for_parent(parent.id);
    if threads.is_empty() {
        return empty_state(false);
    }
    threads.sort_by_key(|thread| std::cmp::Reverse(last_activity_id(thread)));
    let (joined, others): (Vec<_>, Vec<_>) = threads.into_iter().partition(|thread| thread_memberships().is_member(thread.id));
    jsx! {
        <>
            {(!joined.is_empty()).then(|| jsx! {
                <div className={styles::sectionTitle} data-flx="threads.thread-browser.active-threads.section-title.joined">{tr!("Joined")}</div>
            })}
            {items(joined, &on_open)}
            {(!others.is_empty()).then(|| jsx! {
                <div className={styles::sectionTitle} data-flx="threads.thread-browser.active-threads.section-title.others">
                    {tr!("Other active threads")}
                </div>
            })}
            {items(others, &on_open)}
        </>
    }
}

/// Closed threads, a page at a time.
#[component]
pub fn ArchivedThreads(parent: Rc<Channel>, on_open: OnOpen) -> Node {
    let thread_ids = use_state(Vec::<Id>::new);
    let has_more = use_state(|| false);
    let loading = use_state(|| false);
    let parent_id = parent.id;
    let load = Callback::new(move |before: Option<Str>| {
        let Some(current) = rx::untracked(|| channels().get_channel(parent_id)) else { return };
        loading.set(true);
        view::spawn(async move {
            match fetch_archived_threads(&current, ArchivedThreadListKind::Public, before.as_deref()).await {
                Ok(page) => {
                    let mut ids = if before.is_some() { rx::untracked(|| thread_ids.get()) } else { Vec::new() };
                    ids.extend(page.thread_ids);
                    thread_ids.set(ids);
                    has_more.set(page.has_more);
                }
                Err(error) => report_thread_action_error(&error),
            }
            loading.set(false);
        });
    });
    use_effect(parent_id, with!((load) move || {
        thread_ids.set(Vec::new());
        load.call(None);
    }));
    let threads = thread_ids.get().into_iter().filter_map(|id| channel_threads().get_thread(id));
    let threads = threads.filter(|thread| thread.is_archived()).collect::<Vec<_>>();
    let next = threads.last().and_then(|thread| Some(thread.thread_metadata()?.archive_timestamp.iso()));
    let next = next.filter(|_| !loading.get() && has_more.get());
    jsx! {
        <div className={styles::list} data-flx="threads.thread-browser.archived-threads.list">
            {(threads.is_empty() && !loading.get()).then(|| empty_state(false))}
            {items(threads, &on_open)}
            {loading.get().then(|| jsx! {
                <div className={styles::loadMore} data-flx="threads.thread-browser.archived-threads.loading"><Spinner /></div>
            })}
            {next.map(|next| jsx! {
                <div className={styles::loadMore} data-flx="threads.thread-browser.archived-threads.load-more">
                    <Button small={true} fitContent={true} variant={ButtonVariant::Secondary}
                        onClick={move || load.call(Some(next.clone().into()))}
                        data-flx="threads.thread-browser.archived-threads.button.load-more">
                        {tr!("Load more")}
                    </Button>
                </div>
            })}
        </div>
    }
}
