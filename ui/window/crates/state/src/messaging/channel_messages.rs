// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChannelMessages.ts

//! The messages of a channel that are loaded, as one picture that never changes: every method that changes something
//! answers a new one, or the same `Rc` when there was nothing to do. In the middle is the window that is shown; what was
//! trimmed off its ends waits in a buffer on each side, so that scrolling back needs no request.
//!
//! `mergeSeededNewer` and `reconcileSeededWindow` belong to the messages kept from the last visit, which are left out.

mod buffer;
mod cache;
#[cfg(test)]
mod tests;

use self::buffer::MessageBufferSegment;
use super::channel_incoming_message_state_machine::{
    resolve_channel_incoming_message_decision, ChannelIncomingMessageDecision, ChannelIncomingMessageInput,
};
use super::channel_messages_load_state_machine::{
    resolve_channel_messages_load_decision, select_channel_messages_load_restores_trust, ChannelMessagesLoadInput,
    ChannelMessagesLoadMode,
};
use super::message_page_state_machine::merge_ascending_by_id;
use super::messaging_message::{Message, MessageOptions};
use super::uploading_attachment::UploadingAttachment;
use base::constants::jump_constants::jump_types;
use base::constants::limit_constants::{MAX_LOADED_MESSAGES, TRUNCATED_MESSAGE_VIEW_SIZE};
use base::wire::{self, Field};
use base::{Id, Str};
use rustc_hash::FxHashMap;
use std::cell::Cell;
use std::rc::Rc;

/// `jump_types`
pub type JumpType = &'static str;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JumpOptions {
    pub message_id: Option<Id>,
    /// Not that message but the one so many places further.
    pub offset: Option<f64>,
    /// To the newest message.
    pub present: bool,
    pub flash: Option<bool>,
    pub return_to_message_id: Option<Id>,
    pub return_channel_id: Option<Id>,
    pub return_guild_id: Option<Id>,
    pub jump_type: Option<JumpType>,
}

/// A page as the server gave it: the newest message first.
#[derive(Clone, Debug, Default)]
pub struct LoadCompleteOptions<'a> {
    pub window_messages: &'a [wire::Message],
    pub is_before: bool,
    pub is_after: bool,
    pub jump: Option<JumpOptions>,
    pub has_more_before: bool,
    pub has_more_after: bool,
    pub cached: bool,
}

type List = Vec<Rc<Message>>;

#[derive(Clone)]
pub struct ChannelMessages {
    pub channel_id: Id,
    pub ready: bool,
    pub jump_type: JumpType,
    pub jump_destination_id: Option<Id>,
    pub jump_destination_offset: f64,
    pub jump_ticket: u32,
    pub load_generation: u32,
    pub has_jumped: bool,
    pub landed_at_live_edge: bool,
    pub jump_highlight: bool,
    pub jump_return_message_id: Option<Id>,
    pub jump_return_channel_id: Option<Id>,
    pub jump_return_guild_id: Option<Id>,
    pub has_more_before: bool,
    pub has_more_after: bool,
    pub loading_more: bool,
    pub unblurred_message_id: Option<Id>,
    /// It may lack messages; the next chance to ask the server for them is taken.
    pub cached: bool,
    pub error: bool,
    pub version: u32,
    message_list: Rc<List>,
    before_buffer: Rc<MessageBufferSegment>,
    after_buffer: Rc<MessageBufferSegment>,
}

thread_local! {
    static NEXT_LOAD_GENERATION: Cell<u32> = const { Cell::new(0) };
}

fn index_in(list: &[Rc<Message>], id: Id) -> Option<usize> {
    list.iter().position(|message| message.id == id)
}

/// What stands for the same message once with a number of this window and once with one of the server.
fn unsent_correlation_key(message: &Message) -> (Id, Option<Id>, Str) {
    let reference = message.message_reference.as_ref().and_then(|reference| reference.message_id.cloned());
    (message.author.id, reference, message.content.clone())
}

/// `compareStructural` over `toBootStateJSON` without the reactions.
fn same_wire(a: &Message, b: &Message) -> bool {
    let wire = |message: &Message| wire::Message { reactions: Field::Absent, ..message.to_wire() };
    let referenced_call = |message: &Message| message.referenced_message.as_ref().and_then(|message| message.call.clone());
    a.call == b.call && referenced_call(a) == referenced_call(b) && wire(a) == wire(b)
}

fn hydrate_message(messages: &ChannelMessages, raw: &wire::Message, preserve_missing_reactions: bool) -> Rc<Message> {
    let incoming = Message::with_options(raw, MessageOptions { preserve_missing_reactions, ..Default::default() });
    match messages.get(raw.id) {
        Some(current) if same_wire(&current, &incoming) => current,
        _ => Rc::new(incoming),
    }
}

fn preserving(raw: &wire::Message) -> Rc<Message> {
    Rc::new(Message::with_options(raw, MessageOptions { preserve_missing_reactions: true, ..Default::default() }))
}

impl ChannelMessages {
    pub fn new(channel_id: Id) -> Self {
        Self {
            channel_id,
            ready: false,
            jump_type: jump_types::ANIMATED,
            jump_destination_id: None,
            jump_destination_offset: 0.0,
            jump_ticket: 1,
            load_generation: 0,
            has_jumped: false,
            landed_at_live_edge: false,
            jump_highlight: true,
            jump_return_message_id: None,
            jump_return_channel_id: None,
            jump_return_guild_id: None,
            has_more_before: true,
            has_more_after: false,
            loading_more: false,
            unblurred_message_id: None,
            cached: false,
            error: false,
            version: 0,
            message_list: Rc::default(),
            before_buffer: Rc::new(MessageBufferSegment::new(true)),
            after_buffer: Rc::new(MessageBufferSegment::new(false)),
        }
    }

    /// `cloneAnd` of the source.
    pub fn with_patch(&self, patch: impl FnOnce(&mut ChannelMessages)) -> Rc<ChannelMessages> {
        let mut next = self.clone();
        patch(&mut next);
        next.version = self.version.wrapping_add(1);
        Rc::new(next)
    }

    pub fn length(&self) -> usize {
        self.message_list.len()
    }
    /// The window, the oldest first.
    pub fn messages(&self) -> &[Rc<Message>] {
        &self.message_list
    }
    pub fn to_array(&self) -> Vec<Rc<Message>> {
        self.message_list.to_vec()
    }
    /// `forEachBuffered`: also those beside the window.
    pub fn buffered(&self) -> impl DoubleEndedIterator<Item = &Rc<Message>> {
        self.before_buffer.messages().iter().chain(self.message_list.iter()).chain(self.after_buffer.messages())
    }
    pub fn search_from_newest(&self, predicate: impl Fn(&Message) -> bool) -> Option<Rc<Message>> {
        self.buffered().rev().find(|message| predicate(message)).cloned()
    }
    pub fn first(&self) -> Option<Rc<Message>> {
        self.message_list.first().cloned()
    }
    pub fn last(&self) -> Option<Rc<Message>> {
        self.message_list.last().cloned()
    }
    /// The channel's newest, if it is here.
    pub fn newest(&self) -> Option<Rc<Message>> {
        if !self.has_more_after {
            return self.last();
        }
        self.after_buffer.messages().last().filter(|_| self.after_buffer.is_boundary()).cloned()
    }

    /// In the window only.
    pub fn get(&self, id: Id) -> Option<Rc<Message>> {
        self.message_list.iter().find(|message| message.id == id).cloned()
    }
    pub fn get_buffered(&self, id: Id) -> Option<Rc<Message>> {
        self.get(id).or_else(|| self.before_buffer.get(id).or_else(|| self.after_buffer.get(id)).cloned())
    }
    pub fn at_index(&self, index: usize) -> Option<Rc<Message>> {
        self.message_list.get(index).cloned()
    }
    pub fn next_after(&self, id: Id) -> Option<Rc<Message>> {
        self.at_index(self.index_of(id)? + 1)
    }
    pub fn has(&self, id: Id, check_buffers: bool) -> bool {
        self.index_of(id).is_some() || (check_buffers && (self.before_buffer.has(id) || self.after_buffer.has(id)))
    }
    pub fn index_of(&self, id: Id) -> Option<usize> {
        index_in(&self.message_list, id)
    }

    pub fn has_newest_messages(&self) -> bool {
        !self.has_more_after || (self.after_buffer.size() > 0 && self.after_buffer.is_boundary())
    }
    pub fn can_serve_older_from(&self, before_id: Id) -> bool {
        self.before_buffer.size() > 0 && self.message_list.first().is_some_and(|first| first.id == before_id)
    }
    pub fn can_serve_newer_from(&self, after_id: Id) -> bool {
        self.after_buffer.size() > 0 && self.message_list.last().is_some_and(|last| last.id == after_id)
    }

    pub fn update(self: &Rc<Self>, id: Id, updater: impl FnOnce(&Message) -> Message) -> Rc<ChannelMessages> {
        match self.get_buffered(id) {
            Some(current) => self.replace(id, Rc::new(updater(&current))),
            None => self.clone(),
        }
    }

    pub fn replace(self: &Rc<Self>, previous_id: Id, next: Rc<Message>) -> Rc<ChannelMessages> {
        if let Some(index) = self.index_of(previous_id) {
            return self.with_patch(|draft| {
                if let Some(place) = Rc::make_mut(&mut draft.message_list).get_mut(index) {
                    *place = next;
                }
            });
        }
        if self.before_buffer.has(previous_id) {
            return self.with_patch(|draft| Rc::make_mut(&mut draft.before_buffer).replace(previous_id, next));
        }
        if self.after_buffer.has(previous_id) {
            return self.with_patch(|draft| Rc::make_mut(&mut draft.after_buffer).replace(previous_id, next));
        }
        self.clone()
    }

    pub fn remove(&self, id: Id) -> Rc<ChannelMessages> {
        self.with_patch(|draft| draft.drop_ids(&[id]))
    }

    pub fn remove_ids(self: &Rc<Self>, ids: &[Id]) -> Rc<ChannelMessages> {
        if !ids.iter().any(|id| self.has(*id, true)) {
            return self.clone();
        }
        self.with_patch(|draft| draft.drop_ids(ids))
    }

    fn drop_ids(&mut self, ids: &[Id]) {
        Rc::make_mut(&mut self.message_list).retain(|message| !ids.contains(&message.id));
        Rc::make_mut(&mut self.before_buffer).remove_ids(ids);
        Rc::make_mut(&mut self.after_buffer).remove_ids(ids);
    }

    pub fn merge(&self, records: List, prepend: bool, clear_buffer: bool, ordered: bool) -> Rc<ChannelMessages> {
        self.with_patch(|draft| draft.merge_into(records, prepend, clear_buffer, ordered))
    }

    pub fn reset(&self, records: List) -> Rc<ChannelMessages> {
        self.with_patch(|draft| {
            draft.message_list = Rc::new(records);
            Rc::make_mut(&mut draft.before_buffer).clear();
            Rc::make_mut(&mut draft.after_buffer).clear();
        })
    }

    pub fn trim_oldest(self: &Rc<Self>, max_count: usize) -> Rc<ChannelMessages> {
        let overflow = self.length().saturating_sub(max_count);
        if overflow == 0 {
            return self.clone();
        }
        self.with_patch(|draft| {
            let trimmed = Rc::make_mut(&mut draft.message_list).drain(..overflow).collect();
            Rc::make_mut(&mut draft.before_buffer).cache(trimmed, !draft.has_more_before);
            draft.has_more_before = true;
        })
    }

    pub fn trim_newest(self: &Rc<Self>, max_count: usize) -> Rc<ChannelMessages> {
        if self.length() <= max_count {
            return self.clone();
        }
        self.with_patch(|draft| {
            let trimmed = Rc::make_mut(&mut draft.message_list).split_off(max_count);
            Rc::make_mut(&mut draft.after_buffer).cache(trimmed, !draft.has_more_after);
            draft.has_more_after = true;
        })
    }

    pub fn trim_to_window(self: &Rc<Self>, trim_bottom: bool, trim_top: bool) -> Rc<ChannelMessages> {
        if self.length() <= MAX_LOADED_MESSAGES as usize {
            self.clone()
        } else if trim_bottom {
            self.trim_newest(TRUNCATED_MESSAGE_VIEW_SIZE as usize)
        } else if trim_top {
            self.trim_oldest(TRUNCATED_MESSAGE_VIEW_SIZE as usize)
        } else {
            self.clone()
        }
    }

    /// To the newest messages, which wait in the buffer (`has_newest_messages`). What the window showed becomes the buffer of older ones.
    pub fn jump_to_live_edge(&self, limit: usize) -> Rc<ChannelMessages> {
        self.with_patch(|draft| {
            let mut all_after = Rc::make_mut(&mut draft.after_buffer).take_all();
            draft.has_more_after = false;
            let visible = all_after.split_off(all_after.len().saturating_sub(limit));
            let window = std::mem::take(&mut draft.message_list);
            let before = Rc::make_mut(&mut draft.before_buffer);
            before.cache(window.to_vec(), false);
            before.cache(all_after, false);
            draft.merge_into(visible, false, false, false);
            draft.has_more_before = draft.before_buffer.size() > 0;
            draft.has_jumped = true;
            draft.jump_destination_id = None;
            draft.jump_destination_offset = 0.0;
            draft.landed_at_live_edge = true;
            draft.jump_highlight = false;
            draft.forget_return_target();
            draft.jump_ticket += 1;
            draft.ready = true;
            draft.loading_more = false;
        })
    }

    /// `jump.message_id` is loaded already.
    pub fn jump_to_message(&self, message_id: Id, jump: &JumpOptions) -> Rc<ChannelMessages> {
        self.with_patch(|draft| {
            draft.has_jumped = true;
            draft.landed_at_live_edge = false;
            draft.jump_type = jump.jump_type.unwrap_or(jump_types::ANIMATED);
            draft.jump_destination_id = Some(message_id);
            draft.jump_destination_offset = jump.offset.unwrap_or(0.0);
            draft.jump_ticket += 1;
            draft.jump_highlight = jump.flash.unwrap_or(true);
            draft.set_return_target(Some(jump));
            draft.ready = true;
            draft.loading_more = false;
        })
    }

    pub fn clear_jump_target(&self, clear_return_target: bool) -> Rc<ChannelMessages> {
        self.with_patch(|draft| {
            draft.has_jumped = false;
            draft.landed_at_live_edge = false;
            draft.jump_destination_id = None;
            draft.jump_destination_offset = 0.0;
            if clear_return_target {
                draft.forget_return_target();
            }
        })
    }

    fn forget_return_target(&mut self) {
        self.jump_return_message_id = None;
        self.jump_return_channel_id = None;
        self.jump_return_guild_id = None;
    }

    fn set_return_target(&mut self, jump: Option<&JumpOptions>) {
        self.forget_return_target();
        if let Some(jump) = jump.filter(|jump| jump.return_to_message_id.is_some()) {
            self.jump_return_message_id = jump.return_to_message_id;
            self.jump_return_channel_id = jump.return_channel_id.or(Some(self.channel_id));
            self.jump_return_guild_id = jump.return_guild_id;
        }
    }

    pub fn drain_buffered_side(&self, before: bool, limit: usize) -> Rc<ChannelMessages> {
        let next = self.with_patch(|draft| {
            let buffer = Rc::make_mut(if before { &mut draft.before_buffer } else { &mut draft.after_buffer });
            let taken = buffer.take(limit);
            let has_more = buffer.size() > 0 || !buffer.is_boundary();
            draft.merge_into(taken, before, false, false);
            if before {
                draft.has_more_before = has_more;
            } else {
                draft.has_more_after = has_more;
            }
            draft.ready = true;
            draft.loading_more = false;
        });
        next.trim_to_window(before, !before)
    }

    /// A message that just came or is being sent. `truncate_from_top`: the reader is at the end, so old ones may go.
    pub fn apply_incoming_message(self: &Rc<Self>, message: &wire::Message, truncate_from_top: bool) -> Rc<ChannelMessages> {
        let nonce = message.nonce.value().and_then(|nonce| Id::parse(nonce));
        let author = message.author.value().map(|author| author.id);
        let previous = nonce.and_then(|nonce| self.get_buffered(nonce));
        let matched = previous.as_ref().filter(|previous| Some(previous.author.id) == author).map(|previous| previous.id);
        let decision = resolve_channel_incoming_message_decision(ChannelIncomingMessageInput {
            has_nonce_match: matched.is_some(),
            is_upload_placeholder: previous.is_some_and(|previous| UploadingAttachment::is_in_sending_message(&previous)),
            has_more_after: self.has_more_after,
            after_buffer_at_boundary: self.after_buffer.is_boundary(),
        });
        match (decision, matched) {
            (ChannelIncomingMessageDecision::CompleteUploadPlaceholder, Some(placeholder)) => {
                let updated = preserving(message);
                self.remove(placeholder).append_incoming_message(updated, truncate_from_top)
            }
            (ChannelIncomingMessageDecision::ReplaceNonceMessage, Some(pending)) => self.replace(pending, preserving(message)),
            (ChannelIncomingMessageDecision::IgnorePastVisibleWindow { should_clear_after_boundary }, _) => {
                if should_clear_after_boundary {
                    self.after_buffer.set_boundary(false);
                }
                self.clone()
            }
            _ => self.append_incoming_message(hydrate_message(self, message, true), truncate_from_top),
        }
    }

    fn append_incoming_message(&self, message: Rc<Message>, truncate_from_top: bool) -> Rc<ChannelMessages> {
        let merged = self.merge(vec![message], false, false, false);
        if truncate_from_top {
            merged.trim_oldest(TRUNCATED_MESSAGE_VIEW_SIZE as usize)
        } else if self.length() > MAX_LOADED_MESSAGES as usize {
            merged.trim_newest(TRUNCATED_MESSAGE_VIEW_SIZE as usize)
        } else {
            merged
        }
    }

    /// The same as long as no message was changed.
    pub(super) fn list_mark(&self) -> std::rc::Weak<List> {
        Rc::downgrade(&self.message_list)
    }

    pub fn begin_load(&self, jump: Option<&JumpOptions>) -> Rc<ChannelMessages> {
        self.with_patch(|draft| {
            draft.load_generation = NEXT_LOAD_GENERATION.with(|next| {
                next.set(next.get().wrapping_add(1));
                next.get()
            });
            draft.loading_more = true;
            draft.has_jumped = jump.is_some();
            draft.landed_at_live_edge = jump.is_some_and(|jump| jump.present);
            draft.jump_destination_id = jump.and_then(|jump| jump.message_id);
            draft.jump_destination_offset = jump.and_then(|jump| jump.offset).unwrap_or(0.0);
            draft.set_return_target(jump);
            draft.ready = jump.is_none() && draft.ready;
        })
    }

    pub fn apply_loaded_window(&self, options: &LoadCompleteOptions) -> Rc<ChannelMessages> {
        let LoadCompleteOptions { window_messages, is_before, is_after, has_more_before, has_more_after, cached, .. } = *options;
        let jump = options.jump.as_ref();
        let records: List = window_messages.iter().rev().map(|message| hydrate_message(self, message, false)).collect();
        let decision = resolve_channel_messages_load_decision(ChannelMessagesLoadInput {
            is_before,
            is_after,
            has_jump: jump.is_some(),
            was_ready: self.ready,
        });
        let next = if decision.mode == ChannelMessagesLoadMode::Replace {
            let to_a_message = jump.is_some_and(|jump| jump.message_id.is_some() || jump.offset.is_some());
            let is_window_replacement = !is_before && !is_after && !to_a_message;
            let unsent = if is_window_replacement { self.collect_unsent_messages(&records) } else { List::new() };
            let next = self.reset(records);
            if unsent.is_empty() {
                next
            } else {
                next.merge(unsent, false, false, false)
            }
        } else {
            self.merge(records, decision.prepend, true, true).trim_to_window(decision.trim_bottom, decision.trim_top)
        };
        let reaches_live_edge = select_channel_messages_load_restores_trust(decision.mode, is_after, has_more_after);
        next.with_patch(|draft| {
            draft.ready = true;
            draft.loading_more = false;
            draft.jump_type = jump.and_then(|jump| jump.jump_type).unwrap_or(jump_types::ANIMATED);
            draft.jump_highlight = jump.and_then(|jump| jump.flash).unwrap_or(false);
            draft.has_jumped = jump.is_some();
            draft.landed_at_live_edge = jump.is_some_and(|jump| jump.present);
            draft.jump_destination_id = jump.and_then(|jump| jump.message_id);
            draft.jump_destination_offset =
                jump.filter(|jump| jump.message_id.is_some()).and_then(|jump| jump.offset).unwrap_or(0.0);
            if jump.is_some() {
                draft.jump_ticket += 1;
            }
            draft.set_return_target(jump);
            if !decision.preserve_has_more_before {
                draft.has_more_before = has_more_before;
            }
            if !decision.preserve_has_more_after {
                draft.has_more_after = has_more_after;
            }
            draft.cached = if reaches_live_edge { cached } else { draft.cached || cached };
            draft.error = false;
        })
    }

    /// Own messages that are not sent yet and that none of the new `records` turns out to be.
    fn collect_unsent_messages(&self, records: &[Rc<Message>]) -> List {
        let mut unseen: FxHashMap<_, usize> = FxHashMap::default();
        for record in records.iter().filter(|record| !self.has(record.id, true)) {
            *unseen.entry(unsent_correlation_key(record)).or_default() += 1;
        }
        let is_unsent = |message: &&Rc<Message>| message.has_failed() || message.is_sending();
        let mut unsent: List = self.message_list.iter().filter(is_unsent).cloned().collect();
        unsent.retain(|message| match unseen.get_mut(&unsent_correlation_key(message)) {
            Some(available) if *available > 0 => {
                *available -= 1;
                false
            }
            _ => true,
        });
        unsent
    }

    fn merge_into(&mut self, incoming: List, prepend: bool, clear_side_buffer: bool, ordered: bool) {
        let mut new_items = List::new();
        let list = Rc::make_mut(&mut self.message_list);
        for message in incoming {
            let place = match index_in(list, message.id) {
                Some(index) => list.get_mut(index),
                None => index_in(&new_items, message.id).and_then(|index| new_items.get_mut(index)),
            };
            if let Some(place) = place {
                *place = message;
                continue;
            }
            if self.before_buffer.has(message.id) {
                Rc::make_mut(&mut self.before_buffer).remove_ids(&[message.id]);
            } else if self.after_buffer.has(message.id) {
                Rc::make_mut(&mut self.after_buffer).remove_ids(&[message.id]);
            }
            new_items.push(message);
        }
        if clear_side_buffer {
            Rc::make_mut(if prepend { &mut self.before_buffer } else { &mut self.after_buffer }).clear();
        }
        if prepend {
            list.splice(0..0, new_items);
        } else if ordered {
            *list = merge_ascending_by_id(list, new_items, |message| message.id);
        } else {
            list.extend(new_items);
        }
    }
}

/// So the message column can scroll in it.
impl ui_base::scroll_manager::MessageWindow for ChannelMessages {
    fn channel_id(&self) -> Id {
        self.channel_id
    }
    fn ready(&self) -> bool {
        self.ready
    }
    fn loading_more(&self) -> bool {
        self.loading_more
    }
    fn has_more_before(&self) -> bool {
        self.has_more_before
    }
    fn has_more_after(&self) -> bool {
        self.has_more_after
    }
    fn cached(&self) -> bool {
        self.cached
    }
    fn len(&self) -> usize {
        self.length()
    }
    fn id_at(&self, index: usize) -> Option<Id> {
        self.message_list.get(index).map(|message| message.id)
    }
    fn last_is_sending(&self) -> bool {
        self.message_list.last().is_some_and(|message| message.is_sending())
    }
    fn has(&self, id: Id) -> bool {
        ChannelMessages::has(self, id, true)
    }
    fn jump(&self) -> ui_base::scroll_manager::Jump {
        use ui_base::scroll_manager::JumpType;
        ui_base::scroll_manager::Jump {
            destination_id: self.jump_destination_id,
            destination_offset: self.jump_destination_offset as i64,
            ticket: self.jump_ticket,
            kind: match self.jump_type {
                jump_types::INSTANT => JumpType::Instant,
                jump_types::NONE => JumpType::None,
                _ => JumpType::Animated,
            },
            highlight: self.jump_highlight,
            landed_at_live_edge: self.landed_at_live_edge,
            return_message_id: self.jump_return_message_id,
            return_channel_id: self.jump_return_channel_id,
            return_guild_id: self.jump_return_guild_id,
        }
    }
}
