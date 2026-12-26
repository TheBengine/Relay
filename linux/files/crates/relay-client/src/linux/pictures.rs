//! Call video into the page: the Linux side of `video_frames.rs`. A picture is
//! copied into memory the window program can read, which hands it on.
use crate::linux::shell::{self, Memory};
use std::{cell::RefCell, collections::HashMap};

thread_local! {
    static SLOTS: RefCell<HashMap<(String, u32), Memory>> = RefCell::new(HashMap::new());
}

pub(super) fn write(
    _: &(),
    stream: &str,
    slot: u32,
    post: Option<usize>,
    pixels: &[u8],
    event: &str,
) -> Result<(), String> {
    SLOTS.with(|slots| {
        let mut slots = slots.borrow_mut();
        let key = (stream.to_owned(), slot);
        if let Some(bytes) = post {
            if let Some(old) = slots.remove(&key) {
                shell::tell(&serde_json::json!({"op": "forget", "place": old.place()}));
            }
            slots.insert(key.clone(), Memory::new(bytes)?);
        }
        let memory = slots.get_mut(&key).ok_or_else(|| format!("slot {slot} of {stream} was never made"))?;
        memory.fill(pixels)?;
        let told = shell::tell(&serde_json::json!({
            "op": "frame", "place": memory.place(), "bytes": pixels.len(),
            "stream": stream, "slot": slot, "event": event,
        }));
        if told { Ok(()) } else { Err("there is no window".into()) }
    })
}

/// The stream ended: its memory is given back.
pub(super) fn close(stream: &str) {
    SLOTS.with(|slots| {
        slots.borrow_mut().retain(|(owner, _), memory| {
            if owner != stream {
                return true;
            }
            shell::tell(&serde_json::json!({"op": "forget", "place": memory.place()}));
            false
        });
    });
}
