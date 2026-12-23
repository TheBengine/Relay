// SPDX-License-Identifier: AGPL-3.0-or-later

//! Settings that follow the account to every computer: the preferences message, and stores that live in it.
//!
//! A store that lives in a field of it (`makeSyncedField` of the source) says how it becomes the message and back,
//! in the `start()` of its file:
//!
//! ```ignore
//! use host::synced::{field, preferences::PrivacyPreferences, synced_field};
//!
//! synced_field(
//!     field::PRIVACY,                                    // `field: 'privacy'`; it knows the type of the message
//!     privacy_preferences(),
//!     |store| PrivacyPreferences {                       // toMessage: reads the store, what it read is followed
//!         disable_stream_previews: store.disable_stream_previews.get(),
//!         show_active_now: Some(store.show_active_now.get()),
//!         ..Default::default()
//!     },
//!     |store, message| {                                 // applyMessage: runs in a batch
//!         store.disable_stream_previews.set(message.disable_stream_previews);
//!         store.show_active_now.set(message.show_active_now.unwrap_or(true));
//!     },
//! )
//! .debounce_ms(500)                                      // the rest only where the source has it:
//! .merge_remote(|local, incoming| ..)                    // max_encoded_bytes(n), enabled(|| ..), rebase_unsaved(..),
//! .on_server_loaded(|store| ..)                          // merge_settled(..), on_pushed(|store, pushed| ..)
//! .start();
//! ```
//!
//! - A field of a message is an `Option` where "missing" differs from zero (the source's `message.x ?? true`), otherwise a plain
//!   value. Lists are `Vec`, maps `IndexMap<Str, T>`, enums `GuildMemberViewMode::GRID`, 64 bit numbers `i64`/`u64`.
//! - `T` of the store is any `'static` type; the closures get `&T`, so a test can hand them a store of its own.
//! - `persist`, `version` and `syncAcrossTabs` of the source do nothing there and are left out: `UserSettings` keeps the message
//!   on this computer and passes it to other tabs. Where the source calls `makePersistent` too, call `host::storage::persist` as well.
//! - What the source checks before each push (the store must become the same message again after `applyMessage`) is for tests here:
//!   `assert!(verify_roundtrip_stability(&XStore::default(), to_message, apply_message, &message))`.
//! - Without the engine: `user_settings().get_sub_preference(field::EMOJI)`, `.set_sub_preference(field::EMOJI, Rc::new(message))`.

mod base64;
#[allow(unused_variables)]
#[path = "generated/preferences.rs"]
pub mod preferences;
pub mod proto;
mod sha256;
pub mod synced_field;
pub mod synced_field_budget;
pub mod synced_field_roundtrip;
pub mod synced_field_state_machine;
pub mod synced_preferences_codec;
pub mod synced_preferences_engine;

pub use preferences::{field, SyncedPreferences};
pub use synced_field::{set_synced_field_user_settings, synced_field, SyncedField, SyncedFieldUserSettings, SyncedPreferenceMergers};
pub use synced_field_budget::FAVORITE_GIF_MAX_ENCODED_BYTES;
pub use synced_field_roundtrip::verify_roundtrip_stability;

use std::rc::Rc;

/// One field of [`SyncedPreferences`] that holds a message: `field::PRIVACY`.
pub struct Field<M: 'static> {
    pub number: u32,
    /// As in the source: `privacy`.
    pub name: &'static str,
    pub get: fn(&SyncedPreferences) -> Option<Rc<M>>,
    pub set: fn(&mut SyncedPreferences, Rc<M>),
}
impl<M> Clone for Field<M> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<M> Copy for Field<M> {}
