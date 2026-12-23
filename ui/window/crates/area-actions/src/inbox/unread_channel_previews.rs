// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/app/components/floating/UnreadChannelsContent.tsx and UnreadPreviewBudget.ts

//! The first unread messages of each channel, asked for several channels at once and kept until something is read.

use base::{wire, Id};
use host::http::{self, Error};
use host::log::Logger;
use rustc_hash::FxHashMap;
use serde::Deserialize;
use serde_json::{json, Value};
use state::app::endpoints::CHANNEL_MESSAGES_BULK;
use state::app::resettable_states;
use state::messaging::tasks::Shared as Task;
use state::{guild_mature_content_agree, message_references, read_states, Channel, Message};
use std::cell::RefCell;
use std::rc::Rc;
use ui::hooks_shared::Shared;
use view::prelude::*;

const UNREAD_PREVIEW_MESSAGE_LIMIT: usize = 25;
const BULK_PREVIEW_CHANNEL_BATCH_SIZE: usize = 5;
const LOGGER: Logger = Logger::new("UnreadChannelsContent");

#[derive(Clone, Default)]
pub struct ChannelPreviewData {
    pub messages: Rc<[Rc<Message>]>,
    pub oldest_unread_message_id: Option<Id>,
}

/// The oldest unread message and the last one read: with another of these a preview is out of date.
type CacheKey = (Option<Id>, Option<Id>);

struct InFlight {
    batch: u64,
    done: Task<()>,
}

#[derive(Default)]
struct Previews {
    cache: FxHashMap<Id, (CacheKey, ChannelPreviewData)>,
    in_flight: FxHashMap<Id, InFlight>,
    last_batch: u64,
}

thread_local! {
    static PREVIEWS: RefCell<Previews> = RefCell::default();
}

pub fn register() {
    resettable_states::register("UnreadChannelPreviews", || {
        let old = PREVIEWS.with_borrow_mut(|previews| {
            (std::mem::take(&mut previews.cache), std::mem::take(&mut previews.in_flight))
        });
        drop(old);
    });
}

#[derive(Deserialize)]
struct BulkPreviewResponse {
    #[serde(default)]
    channels: Vec<BulkPreviewChannel>,
}
#[derive(Deserialize)]
struct BulkPreviewChannel {
    channel_id: Id,
    #[serde(default)]
    messages: Vec<wire::Message>,
}

enum Place {
    Around(Id),
    After(Id),
    Newest,
}

struct PreviewFetchPlan {
    channel_id: Id,
    cache_key: CacheKey,
    place: Place,
}

impl PreviewFetchPlan {
    fn request(&self) -> Value {
        let id = self.channel_id;
        match self.place {
            Place::Around(around) => json!({"channel_id": id, "limit": UNREAD_PREVIEW_MESSAGE_LIMIT * 2, "around": around}),
            Place::After(after) => json!({"channel_id": id, "limit": UNREAD_PREVIEW_MESSAGE_LIMIT, "after": after}),
            Place::Newest => json!({"channel_id": id, "limit": UNREAD_PREVIEW_MESSAGE_LIMIT}),
        }
    }
}

fn oldest_unread(channel_id: Id) -> Option<Id> {
    let store = read_states();
    store.get_oldest_unread_message_id(channel_id).or_else(|| store.get_visual_unread_message_id(channel_id))
}

fn compute_cache_key(channel_id: Id) -> CacheKey {
    (oldest_unread(channel_id), read_states().ack_message_id(channel_id))
}

fn keep(channel_id: Id, cache_key: CacheKey, data: ChannelPreviewData) {
    let old = PREVIEWS.with_borrow_mut(|previews| previews.cache.insert(channel_id, (cache_key, data)));
    drop(old);
}

fn cached(channel_id: Id, cache_key: CacheKey) -> Option<ChannelPreviewData> {
    PREVIEWS.with_borrow(|previews| {
        previews.cache.get(&channel_id).filter(|(key, _)| *key == cache_key).map(|(_, data)| data.clone())
    })
}

fn build_preview_fetch_plan(channel: &Channel, cache_key: CacheKey) -> Option<PreviewFetchPlan> {
    if guild_mature_content_agree().should_show_gate(Some(channel.id), channel.guild_id) {
        keep(channel.id, cache_key, ChannelPreviewData::default());
        return None;
    }
    let place = match cache_key {
        (Some(oldest_unread), _) => Place::Around(oldest_unread),
        (None, Some(acked)) => Place::After(acked),
        (None, None) => Place::Newest,
    };
    Some(PreviewFetchPlan { channel_id: channel.id, cache_key, place })
}

/// `messages` with the newest first, as the server sends them.
fn build_preview_data(place: &Place, messages: &[wire::Message]) -> ChannelPreviewData {
    let mut records: Vec<Rc<Message>> = messages.iter().rev().map(|message| Rc::new(Message::new(message))).collect();
    if let Place::Around(oldest_unread) = *place {
        if let Some(start) = records.iter().position(|message| message.id == oldest_unread) {
            let messages = records.into_iter().skip(start).take(UNREAD_PREVIEW_MESSAGE_LIMIT).collect();
            return ChannelPreviewData { messages, oldest_unread_message_id: Some(oldest_unread) };
        }
    }
    records.sort_by_key(|message| message.id);
    let surplus = records.len().saturating_sub(UNREAD_PREVIEW_MESSAGE_LIMIT);
    let latest: Rc<[Rc<Message>]> = records.into_iter().skip(surplus).collect();
    ChannelPreviewData { oldest_unread_message_id: latest.first().map(|message| message.id), messages: latest }
}

async fn request(plans: &[PreviewFetchPlan]) -> Result<FxHashMap<Id, Vec<wire::Message>>, Error> {
    let requests: Vec<Value> = plans.iter().map(PreviewFetchPlan::request).collect();
    let answer = http::post(CHANNEL_MESSAGES_BULK).json(&json!({ "requests": requests })).send::<Option<BulkPreviewResponse>>();
    let channels = answer.await?.map(|answer| answer.channels).unwrap_or_default();
    let all: Vec<wire::Message> = channels.iter().flat_map(|entry| entry.messages.iter().cloned()).collect();
    message_references().handle_messages_fetch_success(&all);
    Ok(channels.into_iter().map(|entry| (entry.channel_id, entry.messages)).collect())
}

async fn fetch_preview_batch(plans: Vec<PreviewFetchPlan>) -> Result<(), Error> {
    let answer = request(&plans).await?;
    let mut again = Vec::new();
    for plan in plans {
        let messages = answer.get(&plan.channel_id).map(Vec::as_slice).unwrap_or_default();
        if messages.is_empty() && !matches!(plan.place, Place::Newest) {
            again.push(PreviewFetchPlan { place: Place::Newest, ..plan });
        } else {
            keep(plan.channel_id, plan.cache_key, build_preview_data(&plan.place, messages));
        }
    }
    if again.is_empty() {
        return Ok(());
    }
    let answer = request(&again).await?;
    for plan in again {
        let messages = answer.get(&plan.channel_id).map(Vec::as_slice).unwrap_or_default();
        keep(plan.channel_id, plan.cache_key, build_preview_data(&plan.place, messages));
    }
    Ok(())
}

fn start_batch(plans: Vec<PreviewFetchPlan>) -> Task<()> {
    let ids: Vec<Id> = plans.iter().map(|plan| plan.channel_id).collect();
    let batch = PREVIEWS.with_borrow_mut(|previews| {
        previews.last_batch += 1;
        previews.last_batch
    });
    let done = Task::start({
        let ids = ids.clone();
        async move {
            if let Err(error) = fetch_preview_batch(plans).await {
                LOGGER.error(format!("Failed to fetch previews of unread channels: {error}"));
            }
            let old = PREVIEWS.with_borrow_mut(|previews| {
                let is_own = |id: &&Id| previews.in_flight.get(*id).is_some_and(|known| known.batch == batch);
                let own: Vec<Id> = ids.iter().filter(is_own).copied().collect();
                own.iter().filter_map(|id| previews.in_flight.remove(id)).collect::<Vec<_>>()
            });
            drop(old);
        }
    });
    PREVIEWS.with_borrow_mut(|previews| {
        for id in ids {
            previews.in_flight.insert(id, InFlight { batch, done: done.clone() });
        }
    });
    done
}

fn prefetch_channel_previews(channels: &[Rc<Channel>]) -> Vec<Task<()>> {
    let mut waiting = Vec::new();
    let mut plans = Vec::new();
    for channel in channels {
        let cache_key = compute_cache_key(channel.id);
        if cached(channel.id, cache_key).is_some() {
            continue;
        }
        let in_flight = PREVIEWS.with_borrow(|previews| previews.in_flight.get(&channel.id).map(|known| known.done.clone()));
        match in_flight {
            Some(done) => waiting.push(done),
            None => plans.extend(build_preview_fetch_plan(channel, cache_key)),
        }
    }
    while !plans.is_empty() {
        let rest = plans.split_off(plans.len().min(BULK_PREVIEW_CHANNEL_BATCH_SIZE));
        waiting.push(start_batch(std::mem::replace(&mut plans, rest)));
    }
    waiting
}

pub type ChannelPreviews = Rc<FxHashMap<Id, ChannelPreviewData>>;

/// Without an entry: still on its way. The number changes with the previews.
pub fn use_bulk_channel_previews(channels: Shared<Rc<Channel>>) -> (ChannelPreviews, u32) {
    let version = use_state(|| 0_u32);
    let signature = use_memo(channels.clone(), || {
        channels.iter().map(|channel| (channel.id, compute_cache_key(channel.id))).collect::<Vec<_>>()
    });
    use_effect((channels.clone(), signature), with!((channels) move || {
        let is_active = Rc::new(std::cell::Cell::new(true));
        let waiting = untracked(|| prefetch_channel_previews(&channels));
        view::spawn(with!((is_active) async move {
            for done in waiting {
                done.wait().await;
            }
            if is_active.get() {
                version.update(|version| *version = version.wrapping_add(1));
            }
        }));
        Cleanup::new(move || is_active.set(false))
    }));
    let shown = version.get();
    let previews = use_memo((channels.clone(), shown), || {
        let known = |channel: &Rc<Channel>| Some((channel.id, cached(channel.id, compute_cache_key(channel.id))?));
        Previewed(Rc::new(channels.iter().filter_map(known).collect()))
    });
    (previews.0, shown)
}

#[derive(Clone)]
struct Previewed(ChannelPreviews);
impl PartialEq for Previewed {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: u64) -> wire::Message {
        wire::Message { id: Id(id), channel_id: Id(1), ..Default::default() }
    }
    fn shown(place: Place, ids: impl DoubleEndedIterator<Item = u64>) -> (Vec<u64>, Option<Id>) {
        let messages: Vec<wire::Message> = ids.rev().map(message).collect();
        let data = build_preview_data(&place, &messages);
        (data.messages.iter().map(|message| message.id.0).collect(), data.oldest_unread_message_id)
    }

    #[test]
    fn begins_with_the_oldest_unread() {
        assert_eq!(shown(Place::Around(Id(10)), 1..=50), ((10..=34).collect(), Some(Id(10))));
        assert_eq!(shown(Place::Around(Id(99)), 1..=50), ((26..=50).collect(), Some(Id(26))), "it is gone: the newest");
        assert_eq!(shown(Place::After(Id(3)), 4..=6), (vec![4, 5, 6], Some(Id(4))));
        assert_eq!(shown(Place::Newest, 0..0), (vec![], None));
    }
}
