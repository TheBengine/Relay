//! Relay invitation links never enter the WebView.
//!
//! A Relay invitation (`relay://join?…#…`) carries its secret in the
//! fragment; it must never appear in an HTTP address, preferences or logs.
//! Fluxer puts invite codes in request paths and logs them. So the client
//! only ever sees a random handle, and the link stays here, in memory, for
//! as long as the window lives.
use std::collections::HashMap;

pub const HANDLE_PREFIX: &str = "rlh_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Made on this PC for community `server_id`; may be shared.
    Created { server_id: String },
    /// Pasted by the person to join a community.
    Pasted,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Entry {
    pub link: String,
    pub origin: Origin,
}

#[derive(Default)]
pub struct Handles {
    entries: HashMap<String, Entry>,
}

impl Handles {
    /// Keep `link` and return the handle the client may see.
    pub fn register(&mut self, link: String, origin: Origin) -> String {
        if let Some((handle, _)) = self.entries.iter().find(|(_, e)| e.link == link) {
            return handle.clone();
        }
        let handle = format!("{HANDLE_PREFIX}{}", uuid::Uuid::new_v4().simple());
        self.entries.insert(handle.clone(), Entry { link, origin });
        handle
    }

    pub fn get(&self, handle: &str) -> Option<&Entry> {
        self.entries.get(handle)
    }

    pub fn forget(&mut self, handle: &str) -> Option<Entry> {
        self.entries.remove(handle)
    }

    pub fn is_handle(code: &str) -> bool {
        code.starts_with(HANDLE_PREFIX)
    }
}

impl std::fmt::Debug for Handles {
    /// Never prints a link.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handles")
            .field("count", &self.entries.len())
            .finish()
    }
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("origin", &self.origin)
            .finish()
    }
}
