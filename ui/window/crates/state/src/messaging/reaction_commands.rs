// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/ReactionCommands.tsx

#[cfg(test)]
mod tests;

use super::counted_set_users_fetch::{
    fetch_counted_set_users, load_more_counted_set_users, CountedSetUsersFetchOptions, CountedSetUsersPage,
};
use super::interaction_request_utils::{handle_interaction_access_error, retry_with_exponential_backoff, with_session_query};
use super::tasks::spawn;
use crate::app::endpoints;
#[allow(unused_imports)] // the store's own method goes first
use crate::live::awaited::AwaitedEmoji as _;
use crate::slots::{self, ErrorDialog};
use crate::user::account_limit_utils::block_if_account_limited;
use crate::{forum_posts, message_reactions, messaging_messages, users};
use base::constants::api_error_codes::api_error_codes;
use base::text::encode_uri_component;
use base::wire::{self, Field, ReactionEmoji};
use base::{tr, Id, Str};
use host::http::{self, Error, Request};
use host::log::Logger;
use serde::Deserialize;

const LOGGER: Logger = Logger::new("MessageReactions");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReactionOptimisticType {
    Add,
    Remove,
    RemoveEmoji,
}

fn check_reaction_response(error: &Error) {
    if handle_interaction_access_error(error, tr!("You can't add new reactions while you're timed out.")) {
        return;
    }
    if error.status == 400 && error.has_code(api_error_codes::MAX_REACTIONS) {
        LOGGER.debug("Message is at the reaction limit");
        slots::ERROR_DIALOG.call(ErrorDialog {
            title: tr!("Whoa, this is heavy"),
            message: tr!("This is one heavy message. Some reactions need to be removed before you can add more."),
        });
    }
}

/// Shows it before the server has answered. `user_id`: `None` is this account.
fn optimistic_update(kind: ReactionOptimisticType, channel_id: Id, message_id: Id, emoji: &ReactionEmoji, user_id: Option<Id>) {
    let me = rx::untracked(|| users().current_user_id());
    let Some(actual_user_id) = user_id.or(me) else {
        LOGGER.warn("Skipping optimistic reaction update because user ID is unavailable");
        return;
    };
    let add = kind == ReactionOptimisticType::Add;
    match kind {
        ReactionOptimisticType::Add => message_reactions().handle_reaction_add(message_id, actual_user_id, emoji, None),
        ReactionOptimisticType::Remove => message_reactions().handle_reaction_remove(message_id, actual_user_id, emoji, None),
        ReactionOptimisticType::RemoveEmoji => {
            message_reactions().handle_reaction_remove_emoji(message_id, emoji);
            messaging_messages().handle_remove_reaction_emoji(channel_id, message_id, emoji);
            forum_posts().handle_reaction_clear(channel_id, message_id, Some(emoji));
        }
    }
    if kind != ReactionOptimisticType::RemoveEmoji {
        messaging_messages().handle_reaction(channel_id, message_id, actual_user_id, emoji, true);
        if Some(actual_user_id) == me {
            forum_posts().handle_reaction(channel_id, message_id, emoji, add, true);
        }
    }
    let name = &emoji.name;
    LOGGER.debug(format!("Optimistically applied {kind:?} for message {message_id} with emoji {name} by user {actual_user_id}"));
}

fn emoji_code(emoji: &ReactionEmoji) -> String {
    match emoji.id.value() {
        Some(id) => encode_uri_component(&format!("{}:{id}", emoji.name)),
        None => encode_uri_component(&emoji.name),
    }
}

/// `user_id`: `None` is `@me`.
fn own_url(channel_id: Id, message_id: Id, emoji: &ReactionEmoji, user_id: Option<Id>) -> Str {
    endpoints::channel_message_reaction_query(channel_id, message_id, emoji_code(emoji), user_id.unwrap_or(Id::ME))
}

async fn request_users(
    channel_id: Id,
    message_id: Id,
    emoji: &ReactionEmoji,
    limit: Option<u32>,
    after: Option<Id>,
) -> Result<CountedSetUsersPage, Error> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Answer {
        items: Vec<wire::User>,
        has_more: Option<bool>,
        next_after: Field<Id>,
    }
    let request = http::get(endpoints::channel_message_reaction_users(channel_id, message_id, emoji_code(emoji)));
    let answer = request.query_if("limit", limit).query_if("after", after).send::<Option<Answer>>().await?.unwrap_or_default();
    Ok(CountedSetUsersPage { items: answer.items, has_more: answer.has_more, next_after: answer.next_after.known() })
}

fn perform_reaction_action(
    kind: ReactionOptimisticType,
    request: Request,
    channel_id: Id,
    message_id: Id,
    emoji: &ReactionEmoji,
    user_id: Option<Id>,
) {
    let emoji = emoji.clone();
    rx::batch(|| optimistic_update(kind, channel_id, message_id, &emoji, user_id));
    spawn(async move {
        if let Err(error) = retry_with_exponential_backoff(|| request.clone().done()).await {
            check_reaction_response(&error);
            LOGGER.debug(format!("Reverting optimistic update for reaction in message {message_id}"));
            let back = match kind {
                ReactionOptimisticType::Add => ReactionOptimisticType::Remove,
                _ => ReactionOptimisticType::Add,
            };
            rx::batch(|| optimistic_update(back, channel_id, message_id, &emoji, user_id));
        }
    });
}

fn perform_removal(request: Request) {
    spawn(async move {
        if let Err(error) = retry_with_exponential_backoff(|| request.clone().done()).await {
            check_reaction_response(&error);
        }
    });
}

pub async fn get_reactions(
    channel_id: Id,
    message_id: Id,
    emoji: &ReactionEmoji,
    options: CountedSetUsersFetchOptions,
) -> Result<Vec<wire::User>, Error> {
    let request = |limit, after| request_users(channel_id, message_id, emoji, limit, after);
    fetch_counted_set_users(message_reactions(), message_id, emoji, options, request)
        .await
        .inspect_err(|error| LOGGER.error(format!("Failed to get reactions for message {message_id}: {error}")))
}

pub async fn load_more_reactions(channel_id: Id, message_id: Id, emoji: &ReactionEmoji, total_count: Option<u32>) {
    let request = |limit, after| request_users(channel_id, message_id, emoji, limit, after);
    load_more_counted_set_users(message_reactions(), message_id, emoji, 100, total_count, request).await;
}

pub fn add_reaction(channel_id: Id, message_id: Id, emoji: &ReactionEmoji) {
    if block_if_account_limited() {
        return;
    }
    crate::emoji().record_reaction_emoji_use(emoji);
    LOGGER.debug(format!("Adding reaction {} to message {message_id}", emoji.name));
    let request = with_session_query(http::put(own_url(channel_id, message_id, emoji, None)));
    perform_reaction_action(ReactionOptimisticType::Add, request, channel_id, message_id, emoji, None);
}

/// `user_id`: whose it is; `None` is this account.
pub fn remove_reaction(channel_id: Id, message_id: Id, emoji: &ReactionEmoji, user_id: Option<Id>) {
    LOGGER.debug(format!("Removing reaction {} from message {message_id}", emoji.name));
    let request = with_session_query(http::delete(own_url(channel_id, message_id, emoji, user_id)));
    perform_reaction_action(ReactionOptimisticType::Remove, request, channel_id, message_id, emoji, user_id);
}

/// Not shown before the server says so.
pub fn remove_all_reactions(channel_id: Id, message_id: Id) {
    LOGGER.debug(format!("Removing all reactions from message {message_id} in channel {channel_id}"));
    perform_removal(http::delete(endpoints::channel_message_reactions(channel_id, message_id)));
}

/// Shown at once and, as in the source, not taken back when it fails.
pub fn remove_reaction_emoji(channel_id: Id, message_id: Id, emoji: &ReactionEmoji) {
    LOGGER.debug(format!("Removing all {} reactions from message {message_id} in channel {channel_id}", emoji.name));
    rx::batch(|| optimistic_update(ReactionOptimisticType::RemoveEmoji, channel_id, message_id, emoji, None));
    perform_removal(http::delete(endpoints::channel_message_reaction(channel_id, message_id, emoji_code(emoji))));
}
