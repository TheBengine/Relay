// SPDX-License-Identifier: AGPL-3.0-or-later

//! What needs neither a browser nor the live state: ids, constants, permission
//! arithmetic, dates, numbers, texts. Runs in plain `cargo test`.

mod id;
pub mod unicode_emojis;

pub use id::Id;
