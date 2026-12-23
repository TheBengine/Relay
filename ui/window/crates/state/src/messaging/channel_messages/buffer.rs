// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/ChannelMessages.ts (MessageBufferSegment)

use crate::Message;
use base::constants::limit_constants::MAX_MESSAGE_CACHE_SIZE;
use base::Id;
use std::cell::Cell;
use std::rc::Rc;

/// Messages that were loaded but went out of the window, on one side of it; the oldest first.
#[derive(Clone)]
pub struct MessageBufferSegment {
    from_older_side: bool,
    items: Vec<Rc<Message>>,
    /// Nothing comes beyond these. A cell, as an arriving message may end that without a new window.
    boundary: Cell<bool>,
}

impl MessageBufferSegment {
    pub fn new(from_older_side: bool) -> Self {
        Self { from_older_side, items: Vec::new(), boundary: Cell::new(false) }
    }
    pub fn size(&self) -> usize {
        self.items.len()
    }
    pub fn messages(&self) -> &[Rc<Message>] {
        &self.items
    }
    pub fn is_boundary(&self) -> bool {
        self.boundary.get()
    }
    pub fn set_boundary(&self, value: bool) {
        self.boundary.set(value);
    }
    pub fn clear(&mut self) {
        self.items.clear();
        self.boundary.set(false);
    }
    pub fn has(&self, id: Id) -> bool {
        self.get(id).is_some()
    }
    pub fn get(&self, id: Id) -> Option<&Rc<Message>> {
        self.items.iter().find(|message| message.id == id)
    }
    pub fn remove_ids(&mut self, ids: &[Id]) {
        self.items.retain(|message| !ids.contains(&message.id));
    }
    pub fn replace(&mut self, previous_id: Id, next: Rc<Message>) {
        if let Some(place) = self.items.iter_mut().find(|message| message.id == previous_id) {
            *place = next;
        }
    }

    pub fn cache(&mut self, batch: Vec<Rc<Message>>, boundary_at_insert: bool) {
        if batch.is_empty() {
            return;
        }
        if self.items.is_empty() {
            self.boundary.set(boundary_at_insert);
        }
        let most = MAX_MESSAGE_CACHE_SIZE as usize;
        if self.items.len() + batch.len() > most {
            self.boundary.set(false);
        }
        // What is farthest from the window goes first.
        if self.from_older_side {
            self.items.extend(batch);
            let extra = self.items.len().saturating_sub(most);
            self.items.drain(..extra);
        } else {
            self.items.splice(0..0, batch);
            self.items.truncate(most);
        }
    }

    pub fn take_all(&mut self) -> Vec<Rc<Message>> {
        std::mem::take(&mut self.items)
    }

    /// Those next to the window.
    pub fn take(&mut self, count: usize) -> Vec<Rc<Message>> {
        let count = count.min(self.items.len());
        if self.from_older_side {
            self.items.split_off(self.items.len() - count)
        } else {
            self.items.drain(..count).collect()
        }
    }
}
