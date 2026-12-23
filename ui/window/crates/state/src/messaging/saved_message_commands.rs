// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/SavedMessageCommands.tsx

use super::saved_messages::{SavedMessageEntry, SavedMessageEntryWire};
use super::tasks::Shared;
use crate::app::endpoints;
use crate::notification::inbox_commands::reveal_bookmarks_popout_for_first_save;
use crate::slots::{self, ErrorDialog, Toast};
use crate::threads::thread_commands::load_threads_for_messages;
use crate::{message_references, saved_messages, thread_guilds, users};
use base::constants::api_error_codes::api_error_codes;
use base::constants::limit_constants::SAVED_MESSAGES_PAGE_SIZE;
use base::{tr, wire, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use rx::untracked;
use serde_json::json;
use std::cell::RefCell;

const LOGGER: Logger = Logger::new("SavedMessages");

thread_local! {
    static LOADING_ALL: RefCell<Option<Shared<()>>> = const { RefCell::new(None) };
}

fn show_bookmark_toast(text: Str) {
    slots::TOAST.call(Toast { kind: "success", text });
}

/// Without the offer to buy more.
fn show_max_bookmarks_modal() -> bool {
    let Some(me) = untracked(|| users().current_user()) else { return false };
    slots::ERROR_DIALOG.call(ErrorDialog {
        title: tr!("You're at the bookmark limit"),
        message: tr!(
            "You have {count, plural, one {# bookmark} other {# bookmarks}}, the most your instance admin allows. Remove one to add another.",
            count = me.max_bookmarks()
        ),
    });
    true
}

async fn request_saved_messages(before: Option<Id>) -> Result<Vec<SavedMessageEntryWire>, Error> {
    let request = http::get(endpoints::USER_SAVED_MESSAGES).query("limit", SAVED_MESSAGES_PAGE_SIZE).query_if("before", before);
    Ok(request.send::<Option<_>>().await?.unwrap_or_default())
}

async fn run_saved_messages_fetch(label: &str, append: bool, before: Option<Id>) -> Result<Vec<SavedMessageEntry>, Error> {
    let request_id = saved_messages().handle_fetch_pending();
    LOGGER.debug(label);
    let data = match request_saved_messages(before).await {
        Ok(data) => data,
        Err(error) => {
            saved_messages().fetch_error(request_id, append);
            LOGGER.error(format!("{label} failed: {error}"));
            return Err(error);
        }
    };
    let messages: Vec<wire::Message> = data.iter().filter_map(|entry| entry.message.clone()).collect();
    if untracked(|| thread_guilds().any_active()) {
        let places: Vec<(Id, Option<Id>)> = messages.iter().map(|message| (message.channel_id, message.guild_id.cloned())).collect();
        load_threads_for_messages(&places).await;
    }
    let entries = rx::batch(|| {
        message_references().handle_messages_fetch_success(&messages);
        let entries: Vec<SavedMessageEntry> = data.iter().map(SavedMessageEntry::from_response).collect();
        saved_messages().fetch_success(request_id, &entries, append);
        entries
    });
    LOGGER.debug(format!("Successfully fetched {} saved messages", entries.len()));
    Ok(entries)
}

pub async fn fetch() -> Result<Vec<SavedMessageEntry>, Error> {
    run_saved_messages_fetch("Fetching saved messages", false, None).await
}

pub async fn load_more() -> Result<Vec<SavedMessageEntry>, Error> {
    let store = saved_messages();
    let before = untracked(|| store.get_cursor().filter(|_| store.get_has_more() && !store.get_is_loading_more()));
    let Some(before) = before else { return Ok(Vec::new()) };
    run_saved_messages_fetch(&format!("Loading more saved messages before {before}"), true, Some(before)).await
}

fn is_all_loaded() -> bool {
    untracked(|| saved_messages().fetched() && !saved_messages().get_has_more())
}

pub fn ensure_all_loaded() -> Shared<()> {
    if is_all_loaded() {
        return Shared::ready(());
    }
    if let Some(loading) = LOADING_ALL.with_borrow(Clone::clone) {
        return loading;
    }
    let loading = Shared::start(async {
        while !is_all_loaded() {
            let entries = if untracked(|| saved_messages().fetched()) { load_more().await } else { fetch().await };
            if entries.map_or(true, |entries| entries.is_empty()) {
                break;
            }
        }
        let done = LOADING_ALL.take();
        drop(done);
    });
    LOADING_ALL.set(Some(loading.clone()));
    loading
}

pub async fn create(channel_id: Id, message_id: Id) -> Result<(), Error> {
    LOGGER.debug(format!("Saving message {message_id} from channel {channel_id}"));
    let body = json!({ "channel_id": channel_id, "message_id": message_id });
    if let Err(error) = http::post(endpoints::USER_SAVED_MESSAGES).json(&body).done().await {
        LOGGER.error(format!("Failed to save message {message_id}: {error}"));
        if error.has_code(api_error_codes::MAX_BOOKMARKS) && show_max_bookmarks_modal() {
            return Ok(());
        }
        return Err(error);
    }
    show_bookmark_toast(tr!("Added to bookmarks"));
    reveal_bookmarks_popout_for_first_save();
    LOGGER.debug(format!("Successfully saved message {message_id}"));
    Ok(())
}

pub async fn remove(message_id: Id) -> Result<(), Error> {
    saved_messages().handle_message_delete(message_id);
    LOGGER.debug(format!("Removing message {message_id} from saved messages"));
    if let Err(error) = http::delete(endpoints::user_saved_message(message_id)).done().await {
        LOGGER.error(format!("Failed to remove message {message_id} from saved messages: {error}"));
        return Err(error);
    }
    show_bookmark_toast(tr!("Removed from bookmarks"));
    LOGGER.debug(format!("Successfully removed message {message_id} from saved messages"));
    Ok(())
}
