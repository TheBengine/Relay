//! Decoded video frames from Rust to the page.
//!
//! Rust keeps decoding (keys stay in Rust). Each video stream gets a few
//! WebView2 shared buffers ("slots"). A slot is posted to the page once; after
//! that each frame is a short `frame` event naming the slot. The page copies
//! the bytes into a `VideoFrame` and acks the slot. When every slot is still
//! in use the newest frame is dropped, so a slow page never delays decoding.
//! This file is the bookkeeping only; posting the buffers is the wiring's.

use super::HostEvent;
use serde_json::json;
use std::collections::BTreeMap;

/// Slots per stream: one being shown, one being written, one spare.
pub const SLOTS: usize = 3;
/// Largest frame accepted: 4K RGBA.
pub const MAX_FRAME_BYTES: usize = 3840 * 2160 * 4;
/// Streams at once (cameras plus screen shares), as `rtc::MAX_STREAMS` allows.
pub const MAX_STREAMS: usize = 16;

/// A stream's name on the page: `<user snowflake>:camera` or `:screen`.
pub fn stream_key(user: &str, camera: bool) -> String {
    format!("{user}:{}", if camera { "camera" } else { "screen" })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Write {
    /// Write into this slot's buffer (already known to the page).
    Reuse(u32),
    /// Make a new buffer of at least `bytes` for this slot, post it, then write.
    Post { slot: u32, bytes: usize },
    /// Every slot is still in use, or the frame is too big: skip this frame.
    Drop,
}

#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    capacity: usize,
    busy: bool,
}

#[derive(Default)]
struct Ring {
    slots: [Slot; SLOTS],
    /// Next slot to try, so slots are used in turn.
    next: usize,
    dropped: u64,
}

#[derive(Default)]
pub struct Frames {
    streams: BTreeMap<String, Ring>,
}

impl Frames {
    /// Where to write a frame of `bytes` for `stream`. The slot stays busy
    /// until `ack`.
    pub fn begin(&mut self, stream: &str, bytes: usize) -> Write {
        if bytes == 0 || bytes > MAX_FRAME_BYTES {
            return Write::Drop;
        }
        if !self.streams.contains_key(stream) && self.streams.len() >= MAX_STREAMS {
            return Write::Drop;
        }
        let ring = self.streams.entry(stream.to_owned()).or_default();
        for offset in 0..SLOTS {
            let index = (ring.next + offset) % SLOTS;
            let slot = &mut ring.slots[index];
            if slot.busy {
                continue;
            }
            slot.busy = true;
            ring.next = (index + 1) % SLOTS;
            if slot.capacity >= bytes {
                return Write::Reuse(index as u32);
            }
            slot.capacity = bytes;
            return Write::Post {
                slot: index as u32,
                bytes,
            };
        }
        ring.dropped += 1;
        Write::Drop
    }

    /// The page is done with a slot. Unknown streams and slots are ignored
    /// (a stream that ended, or a page that reloaded).
    pub fn ack(&mut self, stream: &str, slot: u32) {
        if let Some(entry) = self
            .streams
            .get_mut(stream)
            .and_then(|ring| ring.slots.get_mut(slot as usize))
        {
            entry.busy = false;
        }
    }

    /// A write failed before the page heard of it: free the slot again.
    pub fn abandon(&mut self, stream: &str, slot: u32) {
        // Posting may have failed after the previous buffer was closed.
        // Recreate the buffer before telling the page to use this slot.
        if let Some(entry) = self
            .streams
            .get_mut(stream)
            .and_then(|ring| ring.slots.get_mut(slot as usize))
        {
            *entry = Slot::default();
        }
    }

    /// The stream ended: forget its slots (the wiring frees the buffers).
    pub fn end(&mut self, stream: &str) -> bool {
        self.streams.remove(stream).is_some()
    }

    /// A new page: every buffer has to be posted again.
    pub fn reset(&mut self) {
        self.streams.clear();
    }

    pub fn dropped(&self, stream: &str) -> u64 {
        self.streams.get(stream).map_or(0, |ring| ring.dropped)
    }
}

/// The event that tells the page a slot holds a new frame. Pixels are RGBA,
/// rows `width * 4` bytes apart (what `rtc.rs` makes for egui today).
pub fn frame_event(
    stream: &str,
    slot: u32,
    width: u32,
    height: u32,
    timestamp_us: i64,
) -> HostEvent {
    HostEvent::call(json!({
        "type": "frame",
        "stream": stream,
        "slot": slot,
        "width": width,
        "height": height,
        "format": "RGBA",
        "timestampUs": timestamp_us,
    }))
}

/// A stream appeared or ended, so `RelayVoiceEngine` can add or remove the
/// participant's track.
pub fn stream_event(stream: &str, user: &str, camera: bool, active: bool) -> HostEvent {
    HostEvent::call(json!({
        "type": "stream",
        "stream": stream,
        "userId": user,
        "source": if camera { "camera" } else { "screen_share" },
        "active": active,
    }))
}

#[test]
fn failed_posts_recreate_buffers_even_after_every_slot_failed() {
    let mut frames = Frames::default();
    for _ in 0..2 * SLOTS {
        let Write::Post { slot, .. } = frames.begin("share", 4096) else {
            panic!("must post a new buffer after a failed write");
        };
        frames.abandon("share", slot);
    }
}
