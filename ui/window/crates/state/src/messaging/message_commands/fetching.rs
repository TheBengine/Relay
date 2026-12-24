// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/commands/MessageCommands.tsx

use super::LOGGER;
use crate::app::endpoints;
use crate::messaging::channel_messages::{JumpOptions, JumpType, LoadCompleteOptions};
use crate::messaging::message_fetch_state_machine::{
    resolve_message_fetch_preflight_decision, resolve_message_fetch_window_cached, MessageFetchCacheHit, MessageFetchPreflightDecision,
    MessageFetchPreflightInput, MessageFetchWindowTrustInput,
};
use crate::messaging::message_member_load_utils::{
    collect_message_model_guild_member_user_ids, collect_wire_message_guild_member_user_ids,
};
use crate::messaging::message_page_state_machine::{resolve_message_page_state, MessagePageStateInput, MessagePageStateModel};
use crate::messaging::tasks::{all, spawn, Shared};
use crate::navigation::navigation::NavigationMode;
use crate::navigation::navigation_commands;
use crate::{
    channel_chat_reveal, channel_threads, channels, guild_mature_content_agree, guild_members, message_references, messaging_messages,
    read_states, thread_guilds, users, Message,
};
use base::constants::limit_constants::MAX_MESSAGES_PER_CHANNEL;
use base::{wire, Id};
use host::account_work;
use host::gateway::connection;
use host::http::{self, Error, Kind};
use std::cell::RefCell;
use std::collections::HashMap;
use std::convert::Infallible;
use std::rc::Rc;

/// The page as it came; nothing when it was not fetched. The error only with `throw_on_error`.
pub type Fetched = Result<Rc<[wire::Message]>, Error>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FetchMessagesOptions {
    pub throw_on_error: bool,
    /// What is shown stays while it is fetched again.
    pub stale_refetch: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JumpToMessageOptions {
    pub channel_id: Id,
    pub message_id: Id,
    /// On, unless said otherwise.
    pub flash: Option<bool>,
    pub offset: Option<f64>,
    pub return_to_message_id: Option<Id>,
    pub return_channel_id: Option<Id>,
    pub return_guild_id: Option<Id>,
    pub jump_type: Option<JumpType>,
    pub throw_on_error: bool,
}

#[derive(Clone, PartialEq)]
struct FetchKey {
    channel_id: Id,
    before: Option<Id>,
    after: Option<Id>,
    limit: u32,
    jump: Option<JumpOptions>,
    options: FetchMessagesOptions,
}

thread_local! {
    /// With the generation each began in: an answer from before a new session is thrown away, so it must not
    /// stand in for a new request (`RunningFetches.ts`).
    static PENDING_FETCH_PROMISES: RefCell<Vec<(FetchKey, u32, Shared<Fetched>)>> = const { RefCell::new(Vec::new()) };
}

fn should_block_message_fetch(channel_id: Id) -> bool {
    let Some(channel) = channels().get_channel(channel_id).filter(|channel| !channel.is_private()) else { return false };
    channel.is_thread_only() || guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id)
}

fn request_missing_guild_members(channel_id: Id, messages: &[wire::Message]) {
    let Some(guild_id) = channels().get_channel(channel_id).and_then(|channel| channel.guild_id) else { return };
    let user_ids = collect_wire_message_guild_member_user_ids(messages, users().current_user_id());
    if !user_ids.is_empty() {
        spawn(async move {
            guild_members().hydrate_members(guild_id, &user_ids).await;
        });
    }
}

async fn request_channel_messages(key: &FetchKey, around: Option<Id>) -> Result<Vec<wire::Message>, Error> {
    let request = http::get(endpoints::channel_messages(key.channel_id))
        .query_if("before", key.before)
        .query_if("after", key.after)
        .query("limit", key.limit)
        .query_if("around", around);
    Ok(request.retries(2).send::<Option<Vec<wire::Message>>>().await?.unwrap_or_default())
}

fn calculate_message_page_state(key: &FetchKey, messages: &[wire::Message], around: Option<Id>) -> MessagePageStateModel {
    let channel_id = key.channel_id;
    let target_index = around.and_then(|around| messages.iter().position(|message| message.id == around));
    let newest = || channels().get_channel(channel_id).and_then(|channel| channel.last_message_id);
    let known_latest_message_id = around.and_then(|_| read_states().last_message_id(channel_id).or_else(newest));
    let newest_fetched_message_id = messages.first().map(|message| message.id);
    let state = resolve_message_page_state(MessagePageStateInput {
        before: key.before,
        after: key.after,
        limit: key.limit,
        message_count: messages.len(),
        around_message_id: around,
        around_target_index: target_index,
        newest_fetched_message_id,
        known_latest_message_id,
    });
    if let Some(around) = around {
        if state.should_warn_missing_around_target {
            LOGGER.warn(format!("Target message {around} not found in response!"));
        } else if let Some(debug) = &state.around_debug {
            LOGGER.debug(format!(
                "Jump to message {around}: targetIndex={target_index:?}, {debug:?}, hasMoreBefore={}, hasMoreAfter={}, limit={}, \
                 knownLatestMessageId={known_latest_message_id:?}, newestFetched={newest_fetched_message_id:?}",
                state.has_more_before, state.has_more_after, key.limit
            ));
        }
    }
    state
}

fn handle_message_fetch_success(key: &FetchKey, messages: &[wire::Message], page: &MessagePageStateModel, cached: bool) {
    let channel_id = key.channel_id;
    if thread_guilds().any_active() {
        channel_threads().ingest_message_threads(messages);
    }
    messaging_messages().handle_load_messages_success(
        channel_id,
        &LoadCompleteOptions {
            window_messages: messages,
            is_before: page.is_before,
            is_after: page.is_after,
            jump: key.jump.clone(),
            has_more_before: page.has_more_before,
            has_more_after: page.has_more_after,
            cached,
        },
    );
    read_states().handle_load_messages(channel_id, page.is_after, messages);
    message_references().handle_messages_fetch_success(messages);
    request_missing_guild_members(channel_id, messages);
}

pub async fn ensure_members_for_messages(messages: &[Rc<Message>]) {
    let by_guild = rx::untracked(|| {
        let current_user_id = users().current_user_id();
        let mut by_guild: HashMap<Id, Vec<Id>> = HashMap::new();
        for message in messages {
            let Some(guild_id) = message.guild_id else { continue };
            let user_ids = collect_message_model_guild_member_user_ids([&**message], current_user_id);
            let known = by_guild.entry(guild_id).or_default();
            user_ids.into_iter().for_each(|id| if !known.contains(&id) { known.push(id) });
        }
        by_guild.retain(|_, ids| !ids.is_empty());
        by_guild
    });
    let load = |(guild_id, ids): (Id, Vec<Id>)| async move {
        guild_members().hydrate_members(guild_id, &ids).await;
        Ok::<_, Infallible>(())
    };
    let _ = all(by_guild.into_iter().map(load)).await;
}

/// `limit`: `MAX_MESSAGES_PER_CHANNEL`, unless said otherwise.
pub fn jump_to_live_edge(channel_id: Id, limit: Option<u32>) {
    let limit = limit.unwrap_or(MAX_MESSAGES_PER_CHANNEL as u32);
    navigation_commands::clear_message_id_for_channel(channel_id, NavigationMode::default());
    LOGGER.debug(format!("Jumping to present in channel {channel_id}"));
    read_states().clear_sticky_unread(channel_id);
    let jump = JumpOptions { present: true, ..Default::default() };
    if rx::untracked(|| messaging_messages().has_newest_messages(channel_id)) {
        messaging_messages().handle_load_messages_success_cached(channel_id, Some(&jump), None, None, limit);
    } else {
        fetch_messages(channel_id, None, None, limit, Some(jump), FetchMessagesOptions::default());
    }
}

pub fn jump_to_message(options: JumpToMessageOptions) -> Shared<Fetched> {
    let JumpToMessageOptions { channel_id, message_id, .. } = options;
    LOGGER.debug(format!("Jumping to message {message_id} in channel {channel_id}"));
    channel_chat_reveal().request(channel_id);
    let jump = JumpOptions {
        message_id: Some(message_id),
        flash: Some(options.flash.unwrap_or(true)),
        offset: options.offset,
        return_to_message_id: options.return_to_message_id,
        return_channel_id: options.return_channel_id,
        return_guild_id: options.return_guild_id,
        jump_type: options.jump_type,
        present: false,
    };
    let options = FetchMessagesOptions { throw_on_error: options.throw_on_error, ..Default::default() };
    fetch_messages(channel_id, None, None, MAX_MESSAGES_PER_CHANNEL as u32, Some(jump), options)
}

fn get_message_fetch_cache_hit(key: &FetchKey) -> Option<MessageFetchCacheHit> {
    let messages = messaging_messages().get_messages(key.channel_id);
    if !messages.ready || messages.cached {
        return None;
    }
    if key.jump.as_ref().and_then(|jump| jump.message_id).is_some_and(|id| messages.has(id, false)) {
        Some(MessageFetchCacheHit::Jump)
    } else if key.before.is_some_and(|before| messages.can_serve_older_from(before)) {
        Some(MessageFetchCacheHit::Before)
    } else if key.after.is_some_and(|after| messages.can_serve_newer_from(after)) {
        Some(MessageFetchCacheHit::After)
    } else {
        None
    }
}

fn apply_message_fetch_cache_hit(key: &FetchKey, cache_hit: MessageFetchCacheHit) {
    let (jump, before, after) = match cache_hit {
        MessageFetchCacheHit::Jump => (key.jump.as_ref(), None, None),
        MessageFetchCacheHit::Before => (None, key.before, None),
        MessageFetchCacheHit::After => (None, None, key.after),
    };
    messaging_messages().handle_load_messages_success_cached(key.channel_id, jump, before, after, key.limit);
}

/// Begins at once; what is answered need not be waited for. The same page is asked for once at a time.
pub fn fetch_messages(
    channel_id: Id,
    before: Option<Id>,
    after: Option<Id>,
    limit: u32,
    jump: Option<JumpOptions>,
    options: FetchMessagesOptions,
) -> Shared<Fetched> {
    let key = FetchKey { channel_id, before, after, limit, jump, options };
    let nothing = || Shared::ready(Ok(Rc::from([])));
    let generation = messaging_messages().cache_generation();
    let in_flight = PENDING_FETCH_PROMISES.with_borrow(|all| {
        let same = |(known, began, _): &&(FetchKey, u32, Shared<Fetched>)| *known == key && *began == generation;
        all.iter().find(same).map(|(_, _, promise)| promise.clone())
    });
    let decision = rx::untracked(|| {
        resolve_message_fetch_preflight_decision(MessageFetchPreflightInput {
            has_in_flight_request: in_flight.is_some(),
            account_transition_active: account_work::is_suspended(),
            should_block_for_gate: should_block_message_fetch(channel_id),
            cache_hit: get_message_fetch_cache_hit(&key),
        })
    });
    match decision {
        MessageFetchPreflightDecision::UseInFlightRequest => {
            LOGGER.debug(format!("Using in-flight fetchMessages for channel {channel_id} (deduped)"));
            return in_flight.unwrap_or_else(nothing);
        }
        MessageFetchPreflightDecision::WaitForAccountTransition => {
            LOGGER.debug(format!("Holding message fetch for channel {channel_id} until the account transition completes"));
            messaging_messages().handle_load_messages_blocked(channel_id);
            return nothing();
        }
        MessageFetchPreflightDecision::BlockForGate => {
            LOGGER.debug(format!("Skipping message fetch for gated channel {channel_id}"));
            messaging_messages().handle_load_messages_blocked(channel_id);
            return nothing();
        }
        MessageFetchPreflightDecision::UseCache { cache_hit } => {
            apply_message_fetch_cache_hit(&key, cache_hit);
            return nothing();
        }
        MessageFetchPreflightDecision::StartFetch => {}
    }
    let work = key.clone();
    let promise = Shared::start(async move {
        let fetched = run_fetch(&work, generation).await;
        PENDING_FETCH_PROMISES.with_borrow_mut(|all| all.retain(|(known, began, _)| *known != work || *began != generation));
        fetched
    });
    PENDING_FETCH_PROMISES.with_borrow_mut(|all| all.push((key, generation, promise.clone())));
    promise
}

/// Whether what came may still be used.
fn can_commit(channel_id: Id, generation: u32) -> bool {
    if generation != messaging_messages().cache_generation() {
        return false;
    }
    let suspended = account_work::is_suspended();
    if suspended {
        messaging_messages().handle_load_messages_blocked(channel_id);
    }
    !suspended
}

async fn run_fetch(key: &FetchKey, generation: u32) -> Fetched {
    let channel_id = key.channel_id;
    let nothing = || Ok(Rc::from([]));
    if !can_commit(channel_id, generation) {
        return nothing();
    }
    if !key.options.stale_refetch {
        messaging_messages().handle_load_messages(channel_id, key.jump.as_ref());
    }
    let state_of_connection = || (connection().connected.get_untracked(), connection().epoch.get_untracked());
    let (connected_at_request, epoch_at_request) = state_of_connection();
    let time_start = base::time::now();
    LOGGER.debug(format!("Fetching messages for channel {channel_id}"));
    let around = key.jump.as_ref().and_then(|jump| jump.message_id);
    match request_channel_messages(key, around).await {
        Ok(messages) => {
            let (connected_at_response, epoch_at_response) = state_of_connection();
            let cached = resolve_message_fetch_window_cached(MessageFetchWindowTrustInput {
                connected_at_request,
                connected_at_response,
                epoch_at_request,
                epoch_at_response,
            });
            let page = rx::untracked(|| calculate_message_page_state(key, &messages, around));
            let took = base::time::now() - time_start;
            LOGGER.debug(format!("Fetched {} messages for channel {channel_id}, took {took}ms", messages.len()));
            if !can_commit(channel_id, generation) {
                return nothing();
            }
            rx::batch(|| rx::untracked(|| handle_message_fetch_success(key, &messages, &page, cached)));
            Ok(messages.into())
        }
        Err(_) if generation != messaging_messages().cache_generation() => nothing(),
        Err(error) => {
            LOGGER.error(format!("Failed to fetch messages for channel {channel_id}: {error}"));
            if error.kind == Kind::AccountChanged {
                messaging_messages().handle_load_messages_blocked(channel_id);
            } else {
                messaging_messages().handle_load_messages_failure(channel_id);
            }
            if key.options.throw_on_error { Err(error) } else { nothing() }
        }
    }
}
