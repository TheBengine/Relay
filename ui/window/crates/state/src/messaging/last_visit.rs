// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/boot_state/{BootStateBoot,BootStateHydration,BootStateWriter}.ts

//! The newest messages of the channels visited last are kept on the disk and shown until the server answers, also
//! when it cannot be reached. Everything else of the last visit comes from Relay's core, which knows it by itself.

use super::channel_messages::{ChannelMessages, LoadCompleteOptions};
use super::messaging_message::Message;
use super::messaging_messages::messaging_messages;
use crate::{message_references, selected_channel, streamer_mode};
use base::constants::channel_constants::message_states;
use base::{wire, Id, Str};
use host::account_work::Transition;
use host::session::session;
use host::storage::last_visit;
use rustc_hash::{FxHashMap, FxHashSet};
use rx::untracked;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

const MAX_CHANNELS: usize = 25;
const MAX_MESSAGES: usize = 100;
const WRITE_DELAY_MS: f64 = 2_000.0;

#[derive(Serialize, Deserialize)]
struct Page {
    has_more_before: bool,
    /// The newest first, as the server sends them.
    messages: Vec<wire::Message>,
}

#[derive(Default)]
struct LastVisit {
    account: RefCell<Option<Str>>,
    /// Read, and not needed yet.
    pages: RefCell<FxHashMap<Id, String>>,
    /// Shown, and not yet replaced by what the server says.
    shown: RefCell<FxHashSet<Id>>,
    /// The lists as they were written.
    written: RefCell<FxHashMap<Id, Weak<Vec<Rc<Message>>>>>,
    timer: RefCell<Option<host::timers::Timer>>,
    writing: Cell<bool>,
}

thread_local! {
    static LAST: LastVisit = LastVisit::default();
}

/// Puts in what was kept of the channel, unless something is there.
pub(super) fn show(channel_id: Id) -> bool {
    if ChannelMessages::get_cached(channel_id).is_some_and(|messages| messages.ready || messages.length() > 0) {
        return false;
    }
    let Some(text) = LAST.with(|last| last.pages.borrow_mut().remove(&channel_id)) else { return false };
    let Ok(page) = serde_json::from_str::<Page>(&text) else { return false };
    let is_loading = ChannelMessages::get_cached(channel_id).is_some_and(|messages| messages.loading_more);
    let window = ChannelMessages::get_or_create(channel_id).apply_loaded_window(&LoadCompleteOptions {
        window_messages: &page.messages,
        has_more_before: page.has_more_before,
        cached: true,
        ..Default::default()
    });
    ChannelMessages::commit(window.with_patch(|patch| patch.loading_more = is_loading));
    message_references().handle_messages_fetch_success(&page.messages);
    LAST.with(|last| last.shown.borrow_mut().insert(channel_id));
    true
}

pub(super) fn is_shown(channel_id: Id) -> bool {
    LAST.with(|last| last.shown.borrow().contains(&channel_id))
}

/// The server has answered, or the channel is gone: what was kept is no longer wanted.
pub(super) fn is_over(channel_id: Id) {
    LAST.with(|last| {
        last.shown.borrow_mut().remove(&channel_id);
        last.pages.borrow_mut().remove(&channel_id);
    });
}

fn forget_all() {
    LAST.with(|last| {
        last.pages.take();
        last.shown.take();
        last.written.take();
        last.timer.take();
    });
}

fn page_of(messages: &ChannelMessages) -> Option<Page> {
    if !messages.ready || messages.error || messages.cached || messages.has_more_after {
        return None;
    }
    let sent: Vec<_> = messages.to_array().into_iter().filter(|message| message.state == message_states::SENT).collect();
    let kept = &sent[sent.len().saturating_sub(MAX_MESSAGES)..];
    (!kept.is_empty()).then(|| Page {
        has_more_before: messages.has_more_before || kept.len() < sent.len(),
        messages: kept.iter().rev().map(|message| message.to_wire()).collect(),
    })
}

fn visited() -> Vec<Id> {
    let store = selected_channel();
    let mut ids: Vec<Id> = store.current_channel_id().into_iter().collect();
    for visit in store.sorted_recent_visits() {
        if !ids.contains(&visit.channel_id) {
            ids.push(visit.channel_id);
        }
    }
    ids.truncate(MAX_CHANNELS);
    ids
}

fn write() {
    let account = LAST.with(|last| last.account.borrow().clone());
    let Some(account) = account.filter(|_| !untracked(|| streamer_mode().enabled())) else { return };
    let keep = untracked(visited);
    let mut pages = Vec::new();
    LAST.with(|last| {
        let mut written = last.written.borrow_mut();
        written.retain(|id, _| keep.contains(id));
        for id in &keep {
            let Some(messages) = ChannelMessages::get_cached(*id) else { continue };
            let mark = messages.list_mark();
            if written.get(id).is_some_and(|before| before.ptr_eq(&mark)) {
                continue;
            }
            let Some(text) = page_of(&messages).and_then(|page| serde_json::to_string(&page).ok()) else { continue };
            pages.push((id.to_string(), text));
            written.insert(*id, mark);
        }
        last.writing.set(!pages.is_empty());
    });
    if pages.is_empty() {
        return;
    }
    let keep = keep.iter().map(Id::to_string).collect();
    view::spawn(async move {
        let _ = last_visit::write(&account, pages, keep).await;
        LAST.with(|last| last.writing.set(false));
    });
}

fn write_later() {
    LAST.with(|last| {
        if last.account.borrow().is_none() || last.timer.borrow().is_some() {
            return;
        }
        let timer = host::timers::Timer::after(WRITE_DELAY_MS, || {
            let is_writing = LAST.with(|last| {
                // Dropped after it has run.
                let over = last.timer.take();
                view::queue_microtask(move || drop(over));
                last.writing.get()
            });
            if is_writing {
                write_later();
            } else {
                write();
            }
        });
        last.timer.replace(Some(timer));
    });
}

/// Shows the open channel as soon as its messages are read.
fn read(account: Str) {
    view::spawn(async move {
        let pages = last_visit::read(&account).await;
        let is_current = LAST.with(|last| last.account.borrow().as_ref() == Some(&account));
        if !is_current {
            return;
        }
        LAST.with(|last| {
            let mut known = last.pages.borrow_mut();
            for (channel, text) in pages {
                if let Some(id) = Id::parse(&channel) {
                    known.insert(id, text);
                }
            }
        });
        messaging_messages().show_last_visit();
    });
}

fn follow(account: Option<Str>) {
    let before = LAST.with(|last| last.account.replace(account.clone()));
    if before == account {
        return;
    }
    forget_all();
    if let Some(account) = account {
        read(account);
    }
}

fn forget_on_disk(account: Option<Str>) {
    if let Some(account) = account {
        view::spawn(async move { last_visit::forget(&account).await });
    }
}

pub fn start() {
    std::mem::forget(session().on_reset(|transition| {
        // To another account: `follow` hears of it. The session clears the disk of who signs out.
        if transition == Transition::Logout {
            LAST.with(|last| last.account.take());
            forget_all();
        }
    }));
    std::mem::forget(session().on_invalidated(|| {
        let account = LAST.with(|last| last.account.take()).or_else(|| untracked(|| session().account_key()));
        forget_all();
        forget_on_disk(account);
    }));
    std::mem::forget(rx::autorun(|| {
        let account = session().account_key();
        untracked(|| follow(account));
    }));
    std::mem::forget(rx::reaction(
        || streamer_mode().enabled(),
        |enabled, _| {
            if enabled {
                LAST.with(|last| last.written.take());
                forget_on_disk(LAST.with(|last| last.account.borrow().clone()));
            } else {
                write_later();
            }
        },
    ));
    std::mem::forget(rx::autorun(|| {
        messaging_messages().version();
        write_later();
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(id: u64) -> wire::Message {
        let author = serde_json::json!({"id": "5", "username": "mira", "discriminator": "0000", "avatar": null, "flags": 0});
        let message = serde_json::json!({"id": id.to_string(), "channel_id": "9", "author": author, "type": 0, "content": "hello",
            "timestamp": "2026-12-23T10:00:00.000Z", "flags": 0, "pinned": false, "mention_everyone": false});
        serde_json::from_value(message).expect("a message")
    }

    #[test]
    fn the_last_visit_is_shown_until_the_server_answers() {
        let channel = Id(9);
        let (before, after) = ([wire(12), wire(11)], [wire(14)]);
        fn options(window_messages: &[wire::Message]) -> LoadCompleteOptions<'_> {
            LoadCompleteOptions { window_messages, ..Default::default() }
        }
        let seen = ChannelMessages::new(channel).apply_loaded_window(&options(&before));
        let text = page_of(&seen).and_then(|page| serde_json::to_string(&page).ok()).expect("a page");
        LAST.with(|last| last.pages.borrow_mut().insert(channel, text));

        assert!(show(channel));
        assert!(!show(channel), "only once");
        let shown = messaging_messages().get_messages(channel);
        assert_eq!((shown.ready, shown.cached, shown.length()), (true, true, 2));
        assert_eq!(shown.last().map(|message| message.id), Some(Id(12)));
        assert!(page_of(&shown).is_none(), "what was read is not written again");

        messaging_messages().handle_load_messages_success(channel, &options(&after));
        let new = messaging_messages().get_messages(channel);
        assert_eq!((new.cached, new.length(), is_shown(channel)), (false, 1, false));
    }
}
