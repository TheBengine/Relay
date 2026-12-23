// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the window remembers between starts, in the TypeScript window's own places and forms.
//!
//! ```ignore
//! host::storage::persist("SelectedGuild").field("lastSelectedGuildId", &store.last_selected).start();
//! host::storage::app().set(host::storage::keys::UI_SIDEBAR_WIDTH, "240");
//! ```

mod app;
mod backend;
pub mod keys;
pub mod last_visit;
mod persist;
mod queue;
pub mod raw;

pub use app::{app, AppStorage, ScopeChange, StorageChange, UNAUTHENTICATED_SCOPE};
pub use persist::{flush_pending, persist, Field, Persist};

/// Why something could not be stored.
pub type Failure = view::Str;

fn complain(text: &str) {
    let text = format!("[Storage] {text}");
    if cfg!(target_arch = "wasm32") {
        web_sys::console::error_1(&text.into());
    } else {
        eprintln!("{text}");
    }
}
