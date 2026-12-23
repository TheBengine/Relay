// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/hooks/useThreadSearch.ts

use base::Id;
use state::channels;
use state::forum::forum_posts::search_retry_delay_ms;
use state::threads::thread_commands::{search_threads, ThreadSearchResult};
use std::rc::Rc;
use view::prelude::*;

const THREAD_SEARCH_DEBOUNCE_MS: i32 = 300;
const MAX_INDEX_RETRIES: i32 = 6;

#[derive(Clone, PartialEq, Debug)]
pub enum ThreadSearchState {
    Idle,
    Loading,
    Indexing,
    Failed,
    Done(Rc<[Id]>),
}

#[derive(Clone, PartialEq)]
struct Asked {
    parent_id: Id,
    query: Str,
    archived: bool,
}

/// `timer` holds the next step; when it is gone nobody waits for the answer any more.
fn run(asked: Asked, retries: i32, state: State<ThreadSearchState>, timer: std::rc::Weak<std::cell::RefCell<Option<Timer>>>) {
    let Some(parent) = rx::untracked(|| channels().get_channel(asked.parent_id)) else { return };
    view::spawn(async move {
        let result = search_threads(&parent, &asked.query, asked.archived).await;
        let Some(next) = timer.upgrade() else { return };
        match result {
            Ok(ThreadSearchResult::Ok { thread_ids }) => state.set(ThreadSearchState::Done(thread_ids.into())),
            Ok(ThreadSearchResult::Indexing { retry_after_seconds }) if retries < MAX_INDEX_RETRIES => {
                state.set(ThreadSearchState::Indexing);
                let delay = search_retry_delay_ms(retry_after_seconds, retries) as i32;
                *next.borrow_mut() = Some(Timer::after(delay, move || run(asked, retries + 1, state, timer)));
            }
            _ => state.set(ThreadSearchState::Failed),
        }
    });
}

/// What was found, and what searches once more.
pub fn use_thread_search(parent_id: Id, query: &str, archived: bool) -> (ThreadSearchState, Callback) {
    let state = use_state(|| ThreadSearchState::Idle);
    let attempt = use_state(|| 0u32);
    let asked = Asked { parent_id, query: query.trim().to_owned().into(), archived };
    use_effect((asked.clone(), attempt.get()), move || {
        if asked.query.is_empty() {
            state.set(ThreadSearchState::Idle);
            return None;
        }
        if rx::untracked(|| state.get()) != ThreadSearchState::Indexing {
            state.set(ThreadSearchState::Loading);
        }
        let timer = Rc::new(std::cell::RefCell::new(None));
        let later = Rc::downgrade(&timer);
        *timer.borrow_mut() = Some(Timer::after(THREAD_SEARCH_DEBOUNCE_MS, move || run(asked, 0, state, later)));
        Some(move || drop(timer))
    });
    (state.get(), Callback::new(move |()| attempt.set(rx::untracked(|| attempt.get()) + 1)))
}
