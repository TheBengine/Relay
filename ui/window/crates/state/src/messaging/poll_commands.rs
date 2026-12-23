// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/PollCommands.tsx

#[cfg(test)]
mod tests;

use super::counted_set_users_fetch::{
    fetch_counted_set_users, load_more_counted_set_users, CountedSetUsersFetchOptions, CountedSetUsersPage,
};
use super::interaction_request_utils::{handle_interaction_access_error, retry_with_exponential_backoff, with_session_query};
use super::tasks::{spawn, Shared};
use crate::app::endpoints;
use crate::slots::{self, Confirm, Toast};
use crate::user::account_limit_utils::block_if_account_limited;
use crate::{message_poll_votes, messaging_messages, users, Message};
use base::constants::api_error_codes::api_error_codes;
use base::{tr, wire, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const LOGGER: Logger = Logger::new("PollCommands");
const VOTERS_FIRST_PAGE: u32 = 25;
const VOTERS_PAGE: u32 = 100;

struct LastVote {
    serial: u32,
    request: Shared<Result<(), Error>>,
}

thread_local! {
    /// By message; gone when its last vote is settled.
    static VOTES: RefCell<HashMap<Id, LastVote>> = RefCell::default();
}

fn show_error_toast(text: Str) {
    slots::TOAST.call(Toast { kind: "error", text });
}

fn check_poll_response(error: &Error) {
    if handle_interaction_access_error(error, tr!("You can't vote in polls while you're timed out.")) {
        return;
    }
    show_error_toast(match error.code.as_deref().unwrap_or_default() {
        api_error_codes::POLL_EXPIRED => tr!("This poll has ended."),
        api_error_codes::UNKNOWN_POLL_ANSWER => tr!("That answer isn't part of this poll."),
        api_error_codes::CANNOT_SELECT_MULTIPLE_ANSWERS => tr!("This poll only allows one answer."),
        api_error_codes::MAX_POLL_VOTES => tr!("That answer already has the most votes it can get."),
        _ => tr!("Your vote didn't go through. Try again."),
    });
}

#[derive(Clone, Copy)]
struct VoteTarget {
    channel_id: Id,
    message_id: Id,
    user_id: Id,
    anonymous: bool,
}

fn apply_votes(target: VoteTarget, from: &[u32], to: &[u32]) {
    let VoteTarget { channel_id, message_id, user_id, anonymous } = target;
    let votes = message_poll_votes();
    rx::batch(|| {
        if anonymous {
            votes.set_mine(message_id, to);
        } else {
            for answer_id in from.iter().filter(|id| !to.contains(id)) {
                votes.handle_remove(message_id, Some(user_id), answer_id, Some(true));
            }
            for answer_id in to.iter().filter(|id| !from.contains(id)) {
                votes.handle_add(message_id, Some(user_id), answer_id, Some(true));
            }
        }
        messaging_messages().handle_poll_vote(channel_id, message_id);
    });
}

fn is_last_vote(message_id: Id, serial: u32) -> bool {
    VOTES.with_borrow(|votes| votes.get(&message_id).is_some_and(|last| last.serial == serial))
}

/// Shown at once. Votes on one poll reach the server one after the other.
pub fn set_votes(channel_id: Id, message_id: Id, answer_ids: &[u32], anonymous: bool) {
    let Some(user_id) = rx::untracked(|| users().current_user_id()) else { return };
    if !answer_ids.is_empty() && block_if_account_limited() {
        return;
    }
    let mut requested: Vec<u32> = Vec::new();
    for id in answer_ids {
        if !requested.contains(id) {
            requested.push(*id);
        }
    }
    let current = rx::untracked(|| message_poll_votes().get_voted_answer_ids(message_id));
    if current.iter().all(|id| requested.contains(id)) && requested.iter().all(|id| current.contains(id)) {
        return;
    }
    let target = VoteTarget { channel_id, message_id, user_id, anonymous };
    apply_votes(target, &current, &requested);
    message_poll_votes().begin_own_vote(message_id);
    let before = VOTES.with_borrow(|votes| votes.get(&message_id).map(|last| (last.serial, last.request.clone())));
    let (serial, before) = before.map_or((1, None), |(serial, request)| (serial + 1, Some(request)));
    let put = with_session_query(http::put(endpoints::channel_poll_my_answers(channel_id, message_id)));
    let put = put.json(&json!({ "answer_ids": requested }));
    let request = Shared::start(async move {
        if let Some(before) = before {
            let _ = before.wait().await;
        }
        retry_with_exponential_backoff(|| put.clone().done()).await
    });
    VOTES.with_borrow_mut(|votes| votes.insert(message_id, LastVote { serial, request: request.clone() }));
    spawn(async move {
        if let Err(error) = request.wait().await {
            LOGGER.warn(format!("Vote on poll {message_id} failed: {error}"));
            if is_last_vote(message_id, serial) {
                apply_votes(target, &requested, &current);
            }
            check_poll_response(&error);
        }
        message_poll_votes().end_own_vote(message_id);
        if is_last_vote(message_id, serial) {
            let settled = VOTES.with_borrow_mut(|votes| votes.remove(&message_id));
            drop(settled);
        }
    });
}

async fn request_voters(
    channel_id: Id,
    message_id: Id,
    answer_id: u32,
    limit: Option<u32>,
    after: Option<Id>,
) -> Result<CountedSetUsersPage, Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Answer {
        users: Vec<wire::User>,
    }
    let request = http::get(endpoints::channel_poll_answer_voters(channel_id, message_id, answer_id));
    let answer = request.query_if("limit", limit).query_if("after", after).send::<Option<Answer>>().await?;
    let users = answer.unwrap_or_default().users;
    let has_more = limit.is_some_and(|limit| users.len() == limit as usize);
    Ok(CountedSetUsersPage { has_more: Some(has_more), next_after: Some(users.last().map(|user| user.id)), items: users })
}

pub async fn get_voters(
    channel_id: Id,
    message_id: Id,
    answer_id: u32,
    total_count: Option<u32>,
) -> Result<Vec<wire::User>, Error> {
    let options = CountedSetUsersFetchOptions { limit: Some(VOTERS_FIRST_PAGE), after: None, total_count };
    let request = |limit, after| request_voters(channel_id, message_id, answer_id, limit, after);
    fetch_counted_set_users(message_poll_votes(), message_id, &answer_id, options, request).await
}

pub async fn load_more_voters(channel_id: Id, message_id: Id, answer_id: u32, total_count: Option<u32>) {
    let request = |limit, after| request_voters(channel_id, message_id, answer_id, limit, after);
    load_more_counted_set_users(message_poll_votes(), message_id, &answer_id, VOTERS_PAGE, total_count, request).await;
}

async fn end_poll(channel_id: Id, message_id: Id) {
    match http::post(endpoints::channel_poll_expire(channel_id, message_id)).send::<Option<wire::Message>>().await {
        Ok(Some(message)) => {
            messaging_messages().handle_message_update(&message);
        }
        Ok(None) => {}
        Err(error) => {
            LOGGER.warn(format!("Ending poll {message_id} failed: {error}"));
            let failed = || tr!("The poll couldn't be ended. Try again.");
            if !handle_interaction_access_error(&error, failed()) {
                show_error_toast(failed());
            }
        }
    }
}

pub fn confirm_end_poll(message: &Message) {
    let (channel_id, message_id) = (message.channel_id, message.id);
    slots::CONFIRM.call(Confirm {
        title: tr!("End poll now?"),
        description: tr!("Voting stops right away and everyone sees the final results."),
        primary_text: tr!("End poll"),
        primary_variant: "primary",
        on_primary: Rc::new(move || spawn(end_poll(channel_id, message_id))),
    });
}
