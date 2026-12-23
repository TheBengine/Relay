// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/forum/state/ForumReadState.ts

use crate::user::user_guild_settings_commands::update_channel_override;
use crate::{read_states, thread_guilds, thread_memberships, user_guild_settings, Channel};
use base::constants::thread_constants::{channel_override_flags, CHANNEL_OVERRIDE_FLAG_MASK, FORUM_UNREADS_MAX_THREADS};
use base::wire::{self, Field};
use base::Id;
use host::gateway::{connection, event, ThreadRead};
use host::session::session;
use host::timers::{now, Timer};
use indexmap::IndexMap;
use rx::ObsMap;
use std::cell::RefCell;

const FORUM_UNREADS_SENDS_PER_WINDOW: usize = 4;
const FORUM_UNREADS_WINDOW_MS: f64 = 5000.0;
const FORUM_UNREADS_REPLY_TIMEOUT_MS: f64 = 15000.0;

fn override_flags(forum: &Channel) -> u32 {
    user_guild_settings().get_channel_override(forum.guild_id, forum.id).and_then(|over| over.flags).unwrap_or(0)
}

pub fn is_new_posts_unread_enabled(forum: &Channel) -> bool {
    override_flags(forum) & channel_override_flags::NEW_FORUM_THREADS_OFF == 0
}

pub fn set_new_posts_unread_enabled(forum: &Channel, enabled: bool) {
    if !thread_guilds().is_active(forum.guild_id) {
        return;
    }
    let wanted =
        if enabled { channel_override_flags::NEW_FORUM_THREADS_ON } else { channel_override_flags::NEW_FORUM_THREADS_OFF };
    let flags = (override_flags(forum) & !CHANNEL_OVERRIDE_FLAG_MASK) | wanted;
    let updates = wire::ChannelOverride { flags: Field::Is(flags), ..Default::default() };
    update_channel_override(forum.guild_id, forum.id, Some(&updates), false);
}

pub fn has_forum_unread(forum: &Channel) -> bool {
    is_new_posts_unread_enabled(forum) && read_states().has_unread(forum.id)
}

fn is_post_newer_than(post: &Channel, snapshot_id: Id, current_user_id: Option<Id>) -> bool {
    !(post.owner_id.is_some() && post.owner_id == current_user_id) && post.id > snapshot_id
}

#[derive(Clone, Copy)]
struct QueuedAck {
    guild_id: Id,
    forum_id: Id,
    ack_message_id: Id,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PostUnread {
    count: u32,
    ack_message_id: Id,
}

fn post_ack_message_id(post_id: Id) -> Option<Id> {
    read_states().get_if_exists(post_id)?.ack_message_id()
}

/// How many messages of a post that was not joined are new, as the server counts them.
#[derive(Default)]
pub struct ForumReadStateStore {
    snapshots: ObsMap<Id, Id>,
    post_unreads: ObsMap<Id, PostUnread>,
    sent_acks: RefCell<IndexMap<Id, Id>>,
    awaiting: RefCell<IndexMap<Id, f64>>,
    queue: RefCell<IndexMap<Id, QueuedAck>>,
    send_times: RefCell<Vec<f64>>,
    pump: RefCell<Option<Timer>>,
}

rx::store!(pub fn forum_read_state() -> ForumReadStateStore = ForumReadStateStore::default(););

impl ForumReadStateStore {
    pub fn request_post_unreads(&'static self, guild_id: Id, forum_id: Id, post_ids: &[Id]) {
        self.expire_awaiting();
        for post_id in post_ids {
            if thread_memberships().is_member(*post_id) {
                continue;
            }
            let Some(ack_message_id) = post_ack_message_id(*post_id) else { continue };
            let is_sent = self.sent_acks.borrow().get(post_id) == Some(&ack_message_id);
            let mut queue = self.queue.borrow_mut();
            if !is_sent && queue.get(post_id).map(|queued| queued.ack_message_id) != Some(ack_message_id) {
                queue.insert(*post_id, QueuedAck { guild_id, forum_id, ack_message_id });
            }
        }
        self.drain();
    }

    fn expire_awaiting(&self) {
        let now = now();
        let mut sent_acks = self.sent_acks.borrow_mut();
        self.awaiting.borrow_mut().retain(|post_id, sent_at| {
            let waits = now - *sent_at < FORUM_UNREADS_REPLY_TIMEOUT_MS;
            if !waits {
                sent_acks.shift_remove(post_id);
            }
            waits
        });
    }

    fn drain(&'static self) {
        self.pump.take();
        loop {
            let Some(head) = self.queue.borrow().values().next().copied() else { return };
            if !connection().is_connected() {
                self.queue.take();
                return;
            }
            let now = now();
            self.send_times.borrow_mut().retain(|sent_at| now - *sent_at < FORUM_UNREADS_WINDOW_MS);
            let (sends, first) = (self.send_times.borrow().len(), self.send_times.borrow().first().copied());
            if let Some(first) = first.filter(|_| sends >= FORUM_UNREADS_SENDS_PER_WINDOW) {
                self.pump.replace(Some(Timer::after(FORUM_UNREADS_WINDOW_MS - (now - first), move || self.drain())));
                return;
            }
            let same_forum = |entry: &QueuedAck| entry.guild_id == head.guild_id && entry.forum_id == head.forum_id;
            let threads: Vec<ThreadRead> = (self.queue.borrow().iter())
                .filter(|(_, entry)| same_forum(entry))
                .take(FORUM_UNREADS_MAX_THREADS as usize)
                .map(|(post_id, entry)| ThreadRead { thread_id: *post_id, ack_message_id: entry.ack_message_id })
                .collect();
            for entry in &threads {
                self.queue.borrow_mut().shift_remove(&entry.thread_id);
                self.awaiting.borrow_mut().insert(entry.thread_id, now);
                self.sent_acks.borrow_mut().insert(entry.thread_id, entry.ack_message_id);
            }
            self.send_times.borrow_mut().push(now);
            connection().request_forum_unreads(head.guild_id, head.forum_id, &threads);
        }
    }

    fn reset_requests(&self) {
        self.pump.take();
        self.queue.take();
        self.awaiting.take();
        self.sent_acks.take();
    }

    pub fn handle_gateway_ready(&self) {
        self.reset_requests();
    }

    pub fn reset(&self) {
        self.reset_requests();
        rx::batch(|| {
            self.post_unreads.clear();
            self.snapshots.clear();
        });
    }

    pub fn purge_guild(&self, guild_id: Id) {
        self.queue.borrow_mut().retain(|_, entry| entry.guild_id != guild_id);
    }

    pub fn handle_forum_unreads(&self, data: &event::ForumUnreads) {
        rx::batch(|| {
            for entry in &data.threads {
                self.awaiting.borrow_mut().shift_remove(&entry.thread_id);
                let sent = self.sent_acks.borrow().get(&entry.thread_id).copied();
                let count = entry.count.or(0);
                match sent.filter(|ack| count > 0 && Some(*ack) == post_ack_message_id(entry.thread_id)) {
                    Some(ack_message_id) => self.post_unreads.insert(entry.thread_id, PostUnread { count, ack_message_id }),
                    None => _ = self.post_unreads.remove(&entry.thread_id),
                }
            }
        });
    }

    pub fn get_post_unread_count(&self, post_id: Id) -> u32 {
        let Some(entry) = self.post_unreads.get(&post_id) else { return 0 };
        if thread_memberships().is_member(post_id) {
            return 0;
        }
        read_states().version();
        if post_ack_message_id(post_id) == Some(entry.ack_message_id) { entry.count } else { 0 }
    }

    /// While a forum is open its new posts stay marked, though it counts as read.
    pub fn begin_viewing(&self, forum_id: Id) {
        if self.snapshots.contains(&forum_id) {
            return;
        }
        self.reset_requests();
        let state = read_states().get(forum_id);
        self.snapshots.insert(forum_id, state.ack_message_id().unwrap_or_else(|| Id::at(state.ack_timestamp())));
    }

    pub fn end_viewing(&self, forum_id: Id) {
        self.snapshots.remove(&forum_id);
    }

    pub fn get_snapshot(&self, forum_id: Id) -> Option<Id> {
        self.snapshots.get(&forum_id)
    }

    pub fn is_new_post(&self, post: &Channel) -> bool {
        let snapshot = post.parent_id.and_then(|parent| self.snapshots.get(&parent));
        snapshot.is_some_and(|snapshot| is_post_newer_than(post, snapshot, session().user_id()))
    }
}

pub fn start() {
    crate::app::resettable_states::register("ForumReadState", || forum_read_state().reset());
}
