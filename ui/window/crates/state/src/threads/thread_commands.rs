// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/threads/commands/ThreadCommands.ts

use crate::app::endpoints;
use crate::channel::channel::Channel;
use crate::channel::shared_work::SharedWork;
use crate::threads::channel_threads::members_by_thread;
use crate::{channel_threads, channels, thread_guilds, thread_memberships};
use base::constants::channel_constants::channel_types;
use base::constants::thread_constants::{THREAD_CHANNEL_TYPES, THREAD_SEARCH_MAX_LIMIT};
use base::{wire, Id, Str};
use host::http::{self, Error};
use host::log::Logger;
use rx::untracked;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const LOGGER: Logger = Logger::new("Threads");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArchivedThreadListKind {
    Public,
    Private,
    Joined,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArchivedThreadPage {
    pub thread_ids: Vec<Id>,
    pub has_more: bool,
}

#[derive(Default, Deserialize)]
struct ThreadListResponse {
    #[serde(default)]
    threads: Vec<wire::Channel>,
    #[serde(default)]
    members: Vec<wire::ThreadMember>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ThreadPatchBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_archive_duration: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_per_user: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invitable: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ThreadMemberSettingsBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<bool>,
    /// `Some(None)` takes it away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute_config: Option<Option<wire::MuteConfig>>,
}

/// The community, when it has threads; the source throws otherwise.
fn assert_active(guild_id: Option<Id>) -> Result<Id, Error> {
    guild_id.filter(|id| untracked(|| thread_guilds().is_active(*id))).ok_or_else(|| {
        LOGGER.error("Threads are not available in this community");
        Error::default()
    })
}

fn ingest_thread(wire: &wire::Channel, guild_id: Id) -> Option<Rc<Channel>> {
    channel_threads().upsert(wire, Some(guild_id), false)
}

fn with_duration(parent: &Channel, body: &mut serde_json::Value, auto_archive_duration: Option<u32>) {
    if let Some(duration) = auto_archive_duration.or(parent.default_auto_archive_duration()) {
        body["auto_archive_duration"] = duration.into();
    }
}

pub async fn create_thread_from_message(
    parent: &Channel,
    message_id: Id,
    name: &str,
    auto_archive_duration: Option<u32>,
) -> Result<Option<Rc<Channel>>, Error> {
    let guild_id = assert_active(parent.guild_id)?;
    let mut body = json!({ "name": name });
    with_duration(parent, &mut body, auto_archive_duration);
    let path = endpoints::channel_message_threads(parent.id, message_id);
    let thread = http::post(path).json(&body).send::<wire::Channel>().await?;
    Ok(ingest_thread(&thread, guild_id))
}

pub async fn create_thread(
    parent: &Channel,
    name: &str,
    kind: u32,
    auto_archive_duration: Option<u32>,
    invitable: Option<bool>,
) -> Result<Option<Rc<Channel>>, Error> {
    let guild_id = assert_active(parent.guild_id)?;
    let mut body = json!({ "name": name, "type": kind });
    with_duration(parent, &mut body, auto_archive_duration);
    if let Some(invitable) = invitable.filter(|_| kind == channel_types::PRIVATE_THREAD) {
        body["invitable"] = invitable.into();
    }
    let thread = http::post(endpoints::channel_threads(parent.id)).json(&body).send::<wire::Channel>().await?;
    Ok(ingest_thread(&thread, guild_id))
}

fn is_thread(channel: &wire::Channel) -> bool {
    channel.r#type.value().is_some_and(|kind| THREAD_CHANNEL_TYPES.contains(kind))
}

async fn fetch_thread(guild_id: Id, thread_id: Id) -> Result<Option<Rc<Channel>>, Error> {
    let guild_id = assert_active(Some(guild_id))?;
    let thread = http::get(endpoints::channel(thread_id)).send::<Option<wire::Channel>>().await?;
    Ok(thread.filter(is_thread).and_then(|thread| ingest_thread(&thread, guild_id)))
}

pub async fn update_thread(thread: &Channel, body: &ThreadPatchBody) -> Result<(), Error> {
    let guild_id = assert_active(thread.guild_id)?;
    let thread = http::patch(endpoints::channel(thread.id)).json(body).send::<wire::Channel>().await?;
    ingest_thread(&thread, guild_id);
    Ok(())
}

pub async fn delete_thread(thread: &Channel) -> Result<(), Error> {
    assert_active(thread.guild_id)?;
    http::delete(endpoints::channel(thread.id)).done().await
}

pub async fn join_thread(thread: &Channel) -> Result<(), Error> {
    assert_active(thread.guild_id)?;
    http::put(endpoints::channel_thread_member(thread.id, Id::ME)).done().await
}

pub async fn leave_thread(thread: &Channel) -> Result<(), Error> {
    assert_active(thread.guild_id)?;
    http::delete(endpoints::channel_thread_member(thread.id, Id::ME)).done().await?;
    thread_memberships().remove(thread.id);
    Ok(())
}

pub async fn remove_thread_member(thread: &Channel, user_id: Id) -> Result<(), Error> {
    assert_active(thread.guild_id)?;
    http::delete(endpoints::channel_thread_member(thread.id, user_id)).done().await
}

pub async fn update_thread_member_settings(thread: &Channel, body: &ThreadMemberSettingsBody) -> Result<(), Error> {
    assert_active(thread.guild_id)?;
    let path = endpoints::channel_thread_member_settings(thread.id);
    let reply = http::patch(path).json(body).reply().await?;
    if let Ok(member) = serde_json::from_str::<wire::ThreadMember>(&reply.text) {
        thread_memberships().set(thread.id, &member);
    }
    Ok(())
}

pub async fn fetch_archived_threads(
    parent: &Channel,
    kind: ArchivedThreadListKind,
    before: Option<&str>,
) -> Result<ArchivedThreadPage, Error> {
    let guild_id = assert_active(parent.guild_id)?;
    let path = match kind {
        ArchivedThreadListKind::Public => endpoints::channel_threads_archived_public(parent.id),
        ArchivedThreadListKind::Private => endpoints::channel_threads_archived_private(parent.id),
        ArchivedThreadListKind::Joined => endpoints::channel_threads_joined_archived_private(parent.id),
    };
    let before = before.filter(|before| !before.is_empty());
    let body = http::get(path).query_if("before", before).send::<Option<ThreadListResponse>>().await?.unwrap_or_default();
    let members = members_by_thread(&body.members);
    let mut page = ArchivedThreadPage { thread_ids: Vec::new(), has_more: body.has_more };
    rx::batch(|| {
        for thread in &body.threads {
            let member = members.get(&thread.id).copied().or(thread.member.value());
            if channel_threads().upsert_with(thread, member, Some(guild_id), false).is_some() {
                page.thread_ids.push(thread.id);
            }
        }
    });
    Ok(page)
}

pub async fn ensure_thread_loaded(guild_id: Id, thread_id: Id) -> bool {
    if untracked(|| channels().get_channel(thread_id)).is_some() {
        return true;
    }
    if !untracked(|| thread_guilds().is_active(guild_id)) {
        return false;
    }
    match fetch_thread(guild_id, thread_id).await {
        Ok(thread) => thread.is_some(),
        Err(error) => {
            LOGGER.warn(format!("Failed to load thread {thread_id}: {error:?}"));
            false
        }
    }
}

const MAX_THREAD_LOOKUPS_PER_BATCH: usize = 25;
thread_local! {
    static NON_THREAD_CHANNEL_IDS: RefCell<HashSet<Id>> = RefCell::default();
    static UNKNOWN_THREAD_LOOKUPS: RefCell<HashMap<Id, SharedWork<()>>> = RefCell::default();
}

/// `messages`: the channel of each and its community, if it is told.
pub async fn load_threads_for_messages(messages: &[(Id, Option<Id>)]) {
    let pending = untracked(|| {
        let mut pending: Vec<Id> = Vec::new();
        if !thread_guilds().any_active() {
            return pending;
        }
        for (channel_id, guild_id) in messages {
            if pending.len() >= MAX_THREAD_LOOKUPS_PER_BATCH {
                break;
            }
            let hopeless = guild_id.is_some_and(|id| !thread_guilds().is_active(id))
                || channels().get_channel(*channel_id).is_some()
                || NON_THREAD_CHANNEL_IDS.with_borrow(|ids| ids.contains(channel_id));
            if !hopeless && !pending.contains(channel_id) {
                pending.push(*channel_id);
            }
        }
        pending
    });
    let lookups: Vec<SharedWork<()>> = pending.into_iter().map(load_unknown_thread_once).collect();
    for lookup in lookups {
        lookup.wait().await;
    }
}

fn load_unknown_thread_once(channel_id: Id) -> SharedWork<()> {
    if let Some(existing) = UNKNOWN_THREAD_LOOKUPS.with_borrow(|lookups| lookups.get(&channel_id).cloned()) {
        return existing;
    }
    let lookup = SharedWork::start(async move {
        load_unknown_thread(channel_id).await;
        UNKNOWN_THREAD_LOOKUPS.with_borrow_mut(|lookups| lookups.remove(&channel_id));
    });
    UNKNOWN_THREAD_LOOKUPS.with_borrow_mut(|lookups| lookups.insert(channel_id, lookup.clone()));
    lookup
}

async fn load_unknown_thread(channel_id: Id) {
    let not_a_thread = || {
        NON_THREAD_CHANNEL_IDS.with_borrow_mut(|ids| ids.insert(channel_id));
    };
    match http::get(endpoints::channel(channel_id)).send::<Option<wire::Channel>>().await {
        Ok(thread) => match thread.filter(is_thread).and_then(|thread| Some((thread.guild_id.cloned()?, thread))) {
            Some((guild_id, thread)) => {
                ingest_thread(&thread, guild_id);
            }
            None => not_a_thread(),
        },
        Err(error) if matches!(error.status, 403 | 404) => not_a_thread(),
        Err(error) => LOGGER.warn(format!("Failed to load channel {channel_id}: {error:?}")),
    }
}

pub fn ingest_search_threads(threads: &[wire::Channel], members: &[wire::ThreadMember]) {
    let members = members_by_thread(members);
    rx::batch(|| {
        for thread in threads.iter().filter(|thread| thread.guild_id.value().is_some()) {
            let member = members.get(&thread.id).copied().or(thread.member.value());
            channel_threads().upsert_with(thread, member, None, false);
        }
    });
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThreadSearchResult {
    Ok { thread_ids: Vec<Id> },
    Indexing { retry_after_seconds: Option<f64> },
}

/// The answer of a search that is not ready yet (202).
#[derive(Default, Deserialize)]
pub(crate) struct SearchNotReadyBody {
    #[serde(default)]
    pub retry_after: Option<f64>,
}

pub async fn search_threads(parent: &Channel, name: &str, archived: bool) -> Result<ThreadSearchResult, Error> {
    let reply = http::get(endpoints::channel_threads_search(parent.id))
        .query("name", name)
        .query("archived", archived)
        .query("sort_by", "relevance")
        .query("sort_order", "desc")
        .query("limit", THREAD_SEARCH_MAX_LIMIT)
        .reply()
        .await?;
    if reply.status == 202 {
        let body: Option<SearchNotReadyBody> = serde_json::from_str(&reply.text).unwrap_or_default();
        return Ok(ThreadSearchResult::Indexing { retry_after_seconds: body.and_then(|body| body.retry_after) });
    }
    let body: Option<ThreadListResponse> = serde_json::from_str(&reply.text).unwrap_or_default();
    let body = body.unwrap_or_default();
    ingest_search_threads(&body.threads, &body.members);
    let own = body.threads.iter().filter(|thread| thread.parent_id.value() == Some(&parent.id));
    Ok(ThreadSearchResult::Ok { thread_ids: own.map(|thread| thread.id).collect() })
}
