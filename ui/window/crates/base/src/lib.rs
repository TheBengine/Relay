// SPDX-License-Identifier: AGPL-3.0-or-later

//! What needs neither a browser nor the live state: ids, constants, permission
//! arithmetic, dates, numbers, texts. Runs in plain `cargo test`, except for
//! the dates that the browser's `Intl` writes.

/// The tables of `packages/constants`, one module per file: `constants::channel_constants::channel_types::GUILD_TEXT`.
#[path = "generated/constants.rs"]
pub mod constants;
mod id;
pub mod match_sorter;
pub mod numbers;
pub mod perm;
#[path = "generated/permission_texts.rs"]
pub mod permission_texts;
#[doc(hidden)]
#[cfg(not(target_arch = "wasm32"))]
pub mod random_text;
mod remove_accents;
pub mod rules;
pub mod text;
/// Texts used in many places. With values in them: `tr!(texts::X, name = value)`.
#[path = "generated/texts.rs"]
pub mod texts;
pub mod time;
pub mod tr;
pub mod unicode_emojis;
pub mod wire;

pub use id::{Id, EPOCH};
pub use perm::Permissions;
pub use view::Str;
