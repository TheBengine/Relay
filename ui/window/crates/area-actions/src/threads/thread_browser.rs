// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/components/ThreadBrowser.tsx, without private threads, which Relay has not

use super::thread_browser_items::{ActiveThreads, ArchivedThreads, SearchResults};
use super::thread_sign;
use base::constants::thread_constants::THREAD_SEARCH_NAME_MAX_LENGTH;
use base::{texts, tr};
use css::ThreadBrowser as styles;
use icons::{MagnifyingGlassIcon, Weight, XIcon};
use state::threads::thread_action_rules::{can_create_thread_in, ThreadCreateKind};
use state::threads::thread_navigation::{open_create_thread, open_thread_from_event};
use state::{channels, Channel};
use std::rc::Rc;
use ui::button::Button;
use ui::components::form::Input;
use ui::segmented_tabs::{SegmentedTab, SegmentedTabs};
use ui_base::focus_ring::FocusRing;
use ui_base::theme::rem_from_px;
use view::prelude::*;

const ACTIVE: &str = "active";
const ARCHIVED: &str = "archived";

#[component]
fn ThreadSearchInput(value: Str, on_change: Callback<Str>) -> Node {
    let label = tr!("Search threads");
    let sign = jsx! {
        <MagnifyingGlassIcon size={rem_from_px(16.0)} weight={Weight::Bold} data-flx="threads.thread-browser.search.magnifying-glass-icon" />
    };
    let clear = if value.is_empty() {
        Node::Empty
    } else {
        jsx! {
            <FocusRing offset={-2.0} data-flx="threads.thread-browser.search.clear.focus-ring">
                <button type="button" className={styles::searchClear} onClick={with!((on_change) move || on_change.call(Str::default()))}
                    aria-label={tr!(texts::CLEAR_SEARCH)} data-flx="threads.thread-browser.search.clear">
                    <XIcon size={rem_from_px(14.0)} weight={Weight::Bold} data-flx="threads.thread-browser.search.x-icon" />
                </button>
            </FocusRing>
        }
    };
    jsx! {
        <div className={styles::search} role="search" data-flx="threads.thread-browser.search">
            <Input
                type="text"
                value={value}
                onChange={move |event: AnyEvent| on_change.call(event.value().into())}
                placeholder={&label}
                aria-label={label}
                maxLength={THREAD_SEARCH_NAME_MAX_LENGTH}
                autoComplete="off"
                className={styles::searchInput}
                leftIcon={sign}
                rightElement={clear}
                data-flx="threads.thread-browser.search.input"
            />
        </div>
    }
}

#[component]
pub fn ThreadBrowser(parent: Rc<Channel>, on_close: Callback) -> Node {
    let tab = use_state(|| Str::Static(ACTIVE));
    let query = use_state(Str::default);
    let current = channels().get_channel(parent.id).unwrap_or(parent);
    let on_open = Callback::new(with!((on_close) move |(thread, shift): (Rc<Channel>, bool)| {
        on_close.run();
        open_thread_from_event(&thread, shift);
    }));
    let tabs = vec![
        SegmentedTab { id: ACTIVE.into(), label: tr!("Active"), icon: Node::Empty },
        SegmentedTab { id: ARCHIVED.into(), label: tr!("Closed"), icon: Node::Empty },
    ];
    let is_archived = tab.get() == ARCHIVED;
    let threads = if !query.get().trim().is_empty() {
        jsx! { <SearchResults parent={&current} query={query.get()} archived={is_archived} onOpen={on_open} /> }
    } else if is_archived {
        jsx! { <ArchivedThreads parent={&current} onOpen={on_open} /> }
    } else {
        jsx! {
            <div className={styles::list} data-flx="threads.thread-browser.list.active">
                <ActiveThreads parent={&current} onOpen={on_open} />
            </div>
        }
    };
    let create = can_create_thread_in(&current, ThreadCreateKind::Public).then(|| {
        let create = with!((current) move || {
            on_close.run();
            open_create_thread(&current, None);
        });
        jsx! {
            <Button small={true} fitContent={true} onClick={create} data-flx="threads.thread-browser.button.create">{tr!("Create thread")}</Button>
        }
    });
    jsx! {
        <div className={styles::container} data-flx="threads.thread-browser.container">
            <div className={styles::header} data-flx="threads.thread-browser.header">
                {thread_sign(styles::headerIcon, "threads.thread-browser.header-icon")}
                <span className={styles::title} data-flx="threads.thread-browser.title">{tr!("Threads")}</span>
                {create}
            </div>
            <ThreadSearchInput value={query.get()} onChange={move |value: Str| query.set(value)} />
            <SegmentedTabs tabs={tabs} selectedTab={tab.get()} onTabChange={move |id: Str| tab.set(id)} ariaLabel={tr!("Threads")}
                className={styles::tabs} />
            {threads}
        </div>
    }
}
